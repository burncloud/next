use kernel::model::{
    AccountId, ChannelId, CreditId, CustomerType, KeyId, ModelId, Money, PlatformId, RequestId,
    UnixMillis,
};

/// USD 账户默认允许的小额负余额上限绝对值（$5.00，即 `5_000_000_000` 纳单位）。
pub const DEFAULT_USD_OVERDRAFT_LIMIT: u64 = 5_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenUsage {
    /// 不含缓存命中的输入 token。
    pub input_tokens: u64,
    /// 命中缓存的输入 token。
    pub cached_input_tokens: u64,
    /// 含推理 token。
    pub output_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelUsage {
    pub model: ModelId,
    pub tokens: TokenUsage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Debit,
    Credit,
}

/// `Revenue` 和 `Funding` 不带账户，表示平台外部的对手方。一笔入账写两条金额相等的分录：借 `Funding`、贷 `Available(account)`，`reference` 都是同一个 `EntryRef::Credit`，`key` 为 `None`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LedgerAccount {
    Available(AccountId),
    Held(AccountId),
    Revenue,
    Funding,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EntryRef {
    Request(RequestId),
    Credit(CreditId),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    pub reference: EntryRef,
    pub account: LedgerAccount,
    pub key: Option<KeyId>,
    pub direction: Direction,
    pub amount: Money,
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
    pub channel: ChannelId,
    pub model: ModelId,
    pub price: SellingPriceVersionId,
    pub cost: TokenPrices,
    pub selling: TokenPrices,
    pub customer: CustomerType,
    pub at: UnixMillis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyCap {
    pub since: UnixMillis,
    pub limit: Money,
}

/// 钱包为这一次冻结生成的归属令牌。每次成功的 `Wallet::hold` 返回一个新值。调用方只把它原样交还给 `settle` 和 `release`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HoldId(pub String);

/// 一笔尚未结算、也尚未释放的冻结。`hold` 是 `Wallet::hold` 当时返回的 `HoldId`，不是 `key`。调用方把它原样交给 `settle` 或 `release`。`created_at` 是冻结写入时的时刻。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PendingHold {
    pub hold: HoldId,
    pub account: AccountId,
    pub request: RequestId,
    pub key: KeyId,
    pub amount: Money,
    pub created_at: UnixMillis,
}

/// 开户结果。同一账户同一币种再开一次是 `AlreadyOpen`，余额不变，也不写账本行。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Opened {
    Created,
    AlreadyOpen,
}

/// 入账结果。同一账户、同一 `CreditId`、同一金额再入一次是 `AlreadyApplied`，不再追加分录。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Credited {
    Applied,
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
    pub numerator: u64,
    pub denominator: u64,
}

/// 折扣范围。`Model` 只覆盖该模型，`Channel` 覆盖该渠道全部模型。两者是不同的查询键，互不回退。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DiscountScope {
    Model(ModelId),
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
    pub id: OfficialPriceVersionId,
    pub platform: PlatformId,
    pub model: ModelId,
    pub prices: TokenPrices,
    pub effective_at: UnixMillis,
    pub origin: VersionOrigin,
}

/// 渠道折扣版本。查询键是（`channel`，`scope`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscountVersion {
    pub id: DiscountVersionId,
    pub channel: ChannelId,
    pub scope: DiscountScope,
    pub ratio: DiscountRatio,
    pub effective_at: UnixMillis,
    pub origin: VersionOrigin,
}

/// 售价版本。查询键是（`channel`，`model`）。`cost` 是该渠道的进价，`selling` 是对外售价。
/// 售价约定每一项都是进价加百分之五；本契约不计算、不取整，由实现仓库在生成版本时写入。
/// 官网价版本和折扣版本只作来源追溯，不在这里相乘。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SellingPriceVersion {
    pub id: SellingPriceVersionId,
    pub channel: ChannelId,
    pub model: ModelId,
    pub cost: TokenPrices,
    pub selling: TokenPrices,
    pub effective_at: UnixMillis,
    pub official: OfficialPriceVersionId,
    pub discount: DiscountVersionId,
}
