use kernel::model::{
    AccountId, ChannelId, CreditId, CustomerType, KeyId, ModelId, Money, PlatformId, RequestId,
    UnixMillis,
};

/// USD 账户默认允许的小额负余额上限绝对值（$5.00，即 `5_000_000_000` 纳单位）。
pub const DEFAULT_USD_OVERDRAFT_LIMIT: u64 = 5_000_000_000;

/// 单次推理请求的分类 token 用量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenUsage {
    /// 不含缓存命中的输入 token。
    pub input_tokens: u64,
    /// 命中缓存的输入 token。
    pub cached_input_tokens: u64,
    /// 含推理 token。
    pub output_tokens: u64,
}

/// 带模型标识的 token 用量，用于按模型查价计费。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelUsage {
    /// 模型标识。
    pub model: ModelId,
    /// 对应的分类 token 用量。
    pub tokens: TokenUsage,
}

/// 复式记账分录的借贷方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// 借方。
    Debit,
    /// 贷方。
    Credit,
}

/// `Revenue` 和 `Funding` 不带账户，表示平台外部的对手方。一笔入账写两条金额相等的分录：借 `Funding`、贷 `Available(account)`，`reference` 都是同一个 `EntryRef::Credit`，`key` 为 `None`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LedgerAccount {
    /// 某账户的可用余额科目。
    Available(AccountId),
    /// 某账户的冻结余额科目。
    Held(AccountId),
    /// 平台已确认收入科目。
    Revenue,
    /// 外部充值资金对手方科目。
    Funding,
}

/// 分录关联的业务单据引用。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EntryRef {
    /// 关联推理请求号。
    Request(RequestId),
    /// 关联管理员入账单号。
    Credit(CreditId),
}

/// 复式账本中的一条单边分录。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    /// 关联的业务单据引用。
    pub reference: EntryRef,
    /// 记账科目。
    pub account: LedgerAccount,
    /// 发起请求的 API Key 标识；入账分录为 `None`。
    pub key: Option<KeyId>,
    /// 借贷方向。
    pub direction: Direction,
    /// 分录金额。
    pub amount: Money,
    /// 分录记账时刻。
    pub at: UnixMillis,
    /// `Wallet::settle` 写入的每一条分录都是 `Some`，值与传给 `settle` 的 `basis` 相同；入账、冻结和释放写的分录是 `None`。
    pub basis: Option<PricingBasis>,
}

/// 一笔结算按什么价算出来的。`channel` 是实际开始返回 2xx 响应头的渠道，`model` 是官网模型名。
/// `price` 是该渠道在 `at` 时刻生效的售价版本，官网价版本和折扣版本从它反查。
/// `cost` 和 `selling` 是该版本里的进价和售价，必须与版本上的字段一致；售价约定为进价加百分之五，由实现仓库写入，本类型不计算。
/// `at` 是请求到达时刻，不是结算时刻。必须与 `Quoted::version` 给出的版本一致：`channel`、`model`、`price`、`cost`、`selling` 都取自该版本。`cost` 与 `selling` 的六项单价币种都必须是 `USD`，且 `at` 与六项单价不得超过 `i64::MAX`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PricingBasis {
    /// 实际提供响应的渠道标识。
    pub channel: ChannelId,
    /// 官网模型标识。
    pub model: ModelId,
    /// 生效的售价版本标识。
    pub price: SellingPriceVersionId,
    /// 该售价版本对应的渠道进价。
    pub cost: TokenPrices,
    /// 该售价版本对应的对外售价。
    pub selling: TokenPrices,
    /// 请求时账户所属的客户类型。
    pub customer: CustomerType,
    /// 请求到达时刻。
    pub at: UnixMillis,
}

/// 冻结准入时检查的密钥消费限额窗口与上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyCap {
    /// 限额统计起始时刻。
    pub since: UnixMillis,
    /// 统计窗口内允许消耗的最大金额。
    pub limit: Money,
}

/// 钱包为这一次冻结生成的归属令牌。每次成功的 `Wallet::hold` 返回一个新值。调用方只把它原样交还给 `settle` 和 `release`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HoldId(pub String);

/// 一笔尚未结算、也尚未释放的冻结。`hold` 是 `Wallet::hold` 当时返回的 `HoldId`，不是 `key`。调用方把它原样交给 `settle` 或 `release`。`created_at` 是冻结写入时的时刻。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PendingHold {
    /// 该笔冻结的归属令牌。
    pub hold: HoldId,
    /// 冻结所属账户标识。
    pub account: AccountId,
    /// 冻结关联的请求标识。
    pub request: RequestId,
    /// 发起冻结的 API Key 标识。
    pub key: KeyId,
    /// 当前冻结锁定的金额。
    pub amount: Money,
    /// 冻结写入时刻。
    pub created_at: UnixMillis,
}

/// 开户结果。同一账户同一币种再开一次是 `AlreadyOpen`，余额不变，也不写账本行。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Opened {
    /// 首次开户，新建了余额为 0 的余额行。
    Created,
    /// 该账户在此币种下已开户，余额行未改动。
    AlreadyOpen,
}

/// 入账结果。同一账户、同一 `CreditId`、同一金额再入一次是 `AlreadyApplied`，不再追加分录。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Credited {
    /// 首次入账生效并追加了复式分录。
    Applied,
    /// 同一单号与金额已入账，未重复追加分录。
    AlreadyApplied,
}

/// 官网价版本标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OfficialPriceVersionId(pub String);

/// 渠道折扣版本标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscountVersionId(pub String);

/// 售价版本标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SellingPriceVersionId(pub String);

/// 版本来源。只有名字，不含抓取原文、上游地址或密钥。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VersionOrigin(pub String);

/// 整数折扣比例，`numerator / denominator`。不规定取整。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiscountRatio {
    /// 折扣比例分子。
    pub numerator: u64,
    /// 折扣比例分母。
    pub denominator: u64,
}

/// 折扣范围。`Model` 只覆盖该模型，`Channel` 覆盖该渠道全部模型。两者是不同的查询键，互不回退。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DiscountScope {
    /// 仅作用于指定模型。
    Model(ModelId),
    /// 作用于该渠道下的全部模型。
    Channel,
}

/// 与 `TokenUsage` 对齐的三类 token 单价。每项都是每百万 token 的价格，金额是 `Money` 的整数最小单位，币种是 `USD`，不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenPrices {
    /// 不含缓存命中的输入 token 单价，每百万 token。
    pub input: Money,
    /// 命中缓存的输入 token 单价，每百万 token。
    pub cached_input: Money,
    /// 含推理 token 的输出 token 单价，每百万 token。
    pub output: Money,
}

/// 官网价版本。查询键是（`platform`，`model`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OfficialPriceVersion {
    /// 官网价版本标识。
    pub id: OfficialPriceVersionId,
    /// 上游平台标识。
    pub platform: PlatformId,
    /// 官网模型标识。
    pub model: ModelId,
    /// 该版本的分类 token 单价。
    pub prices: TokenPrices,
    /// 版本生效时刻。
    pub effective_at: UnixMillis,
    /// 版本来源名称。
    pub origin: VersionOrigin,
}

/// 渠道折扣版本。查询键是（`channel`，`scope`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscountVersion {
    /// 折扣版本标识。
    pub id: DiscountVersionId,
    /// 所属渠道标识。
    pub channel: ChannelId,
    /// 折扣作用范围（单模型或整渠道）。
    pub scope: DiscountScope,
    /// 整数折扣比例。
    pub ratio: DiscountRatio,
    /// 版本生效时刻。
    pub effective_at: UnixMillis,
    /// 版本来源名称。
    pub origin: VersionOrigin,
}

/// 售价版本。查询键是（`channel`，`model`）。`cost` 是该渠道的进价，`selling` 是对外售价。
/// 售价约定每一项都是进价加百分之五；本契约不计算、不取整，由实现仓库在生成版本时写入。
/// 官网价版本和折扣版本只作来源追溯，不在这里相乘。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SellingPriceVersion {
    /// 售价版本标识。
    pub id: SellingPriceVersionId,
    /// 所属渠道标识。
    pub channel: ChannelId,
    /// 官网模型标识。
    pub model: ModelId,
    /// 该渠道的进价单价。
    pub cost: TokenPrices,
    /// 对外销售单价。
    pub selling: TokenPrices,
    /// 版本生效时刻。
    pub effective_at: UnixMillis,
    /// 追溯来源的官网价版本标识。
    pub official: OfficialPriceVersionId,
    /// 追溯来源的渠道折扣版本标识。
    pub discount: DiscountVersionId,
}
