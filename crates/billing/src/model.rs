use kernel::model::{
    AccountId, ChannelId, CreditId, CustomerType, KeyId, ModelId, Money, PlatformId, RequestId,
    UnixMillis,
};

/// USD 账户默认允许的小额负余额上限绝对值（$5.00，即 `5_000_000_000` 纳单位）。
pub const DEFAULT_USD_OVERDRAFT_LIMIT: u64 = 5_000_000_000;

/// 单次推理请求的分类 token 用量。仅当上游给出含命中的总输入时，归一化阶段减一次缓存命中。
/// 缓存数超过该总输入时拒绝。已经分列的输入不再扣减。输出已含推理时同理，不再累加。
///
/// ```
/// use billing::model::TokenUsage;
/// let normalized = TokenUsage::new(40, 60, 8);
/// assert_eq!(normalized.input_tokens + normalized.cached_input_tokens, 100);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct TokenUsage {
    /// 不含缓存命中的输入 token。
    pub input_tokens: u64,
    /// 命中缓存的输入 token。
    pub cached_input_tokens: u64,
    /// 含推理 token。
    pub output_tokens: u64,
}

impl TokenUsage {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(input_tokens: u64, cached_input_tokens: u64, output_tokens: u64) -> Self {
        Self {
            input_tokens,
            cached_input_tokens,
            output_tokens,
        }
    }
}

/// 带模型标识的 token 用量，用于按模型查价计费。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ModelUsage {
    /// 模型标识。
    pub model: ModelId,
    /// 对应的分类 token 用量。
    pub tokens: TokenUsage,
}

impl ModelUsage {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(model: ModelId, tokens: TokenUsage) -> Self {
        Self { model, tokens }
    }
}

/// 复式记账分录的借贷方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Direction {
    /// 借方。
    Debit,
    /// 贷方。
    Credit,
}

/// `Revenue` 和 `Funding` 不带账户，表示平台外部的对手方。一笔入账写两条金额相等的分录：借 `Funding`、贷 `Available(account)`，`reference` 都是同一个 `EntryRef::Credit`，`key` 为 `None`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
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
#[non_exhaustive]
pub enum EntryRef {
    /// 关联推理请求号。
    Request(RequestId),
    /// 关联管理员入账单号。
    Credit(CreditId),
}

/// 复式账本中的一条单边分录。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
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

impl Entry {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        reference: EntryRef,
        account: LedgerAccount,
        key: Option<KeyId>,
        direction: Direction,
        amount: Money,
        at: UnixMillis,
        basis: Option<PricingBasis>,
    ) -> Self {
        Self {
            reference,
            account,
            key,
            direction,
            amount,
            at,
            basis,
        }
    }
}

/// 一笔结算按什么价算出来的。`channel` 是实际开始返回 2xx 响应头的渠道，`model` 是官网模型名。
/// `price` 是该渠道在 `at` 时刻生效的售价版本，官网价版本和折扣版本从它反查。
/// `cost` 和 `selling` 是该版本里的进价和售价，必须与版本上的字段一致；售价约定为进价加百分之五，由实现仓库写入，本类型不计算。
/// `at` 是请求到达时刻，不是结算时刻。必须与 `Quoted::version` 给出的版本一致：`channel`、`model`、`price`、`cost`、`selling` 都取自该版本。`cost` 与 `selling` 的六项单价币种都必须是 `USD`，且 `at` 与六项单价不得超过 `i64::MAX`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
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

impl PricingBasis {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        channel: ChannelId,
        model: ModelId,
        price: SellingPriceVersionId,
        cost: TokenPrices,
        selling: TokenPrices,
        customer: CustomerType,
        at: UnixMillis,
    ) -> Self {
        Self {
            channel,
            model,
            price,
            cost,
            selling,
            customer,
            at,
        }
    }
}

/// 冻结准入时检查的密钥消费限额窗口与上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct KeyCap {
    /// 限额统计起始时刻。
    pub since: UnixMillis,
    /// 统计窗口内允许消耗的最大金额。
    pub limit: Money,
}

impl KeyCap {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(since: UnixMillis, limit: Money) -> Self {
        Self { since, limit }
    }
}

/// 钱包为这一次冻结生成的归属令牌。每次成功的 `Wallet::hold` 返回一个新值。调用方只把它原样交还给 `settle` 和 `release`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct HoldId(pub String);

impl HoldId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 一笔尚未结算、也尚未释放的冻结。`hold` 是 `Wallet::hold` 当时返回的 `HoldId`，不是 `key`。调用方把它原样交给 `settle` 或 `release`。`created_at` 是冻结写入时的时刻。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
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

impl PendingHold {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        hold: HoldId,
        account: AccountId,
        request: RequestId,
        key: KeyId,
        amount: Money,
        created_at: UnixMillis,
    ) -> Self {
        Self {
            hold,
            account,
            request,
            key,
            amount,
            created_at,
        }
    }
}

/// 开户结果。同一账户同一币种再开一次是 `AlreadyOpen`，余额不变，也不写账本行。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Opened {
    /// 首次开户，新建了余额为 0 的余额行。
    Created,
    /// 该账户在此币种下已开户，余额行未改动。
    AlreadyOpen,
}

/// 入账结果。同一账户、同一 `CreditId`、同一金额再入一次是 `AlreadyApplied`，不再追加分录。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Credited {
    /// 首次入账生效并追加了复式分录。
    Applied,
    /// 同一单号与金额已入账，未重复追加分录。
    AlreadyApplied,
}

/// 官网价版本标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct OfficialPriceVersionId(pub String);

impl OfficialPriceVersionId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 渠道折扣版本标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct DiscountVersionId(pub String);

impl DiscountVersionId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 售价版本标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SellingPriceVersionId(pub String);

impl SellingPriceVersionId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 版本来源。只有名字，不含抓取原文、上游地址或密钥。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct VersionOrigin(pub String);

impl VersionOrigin {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 整数折扣比例，`numerator / denominator`。不规定取整。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct DiscountRatio {
    /// 折扣比例分子。
    pub numerator: u64,
    /// 折扣比例分母。
    pub denominator: u64,
}

impl DiscountRatio {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(numerator: u64, denominator: u64) -> Self {
        Self {
            numerator,
            denominator,
        }
    }
}

/// 折扣范围。`Model` 只覆盖该模型，`Channel` 覆盖该渠道全部模型。两者是不同的查询键，互不回退。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DiscountScope {
    /// 仅作用于指定模型。
    Model(ModelId),
    /// 作用于该渠道下的全部模型。
    Channel,
}

/// 与 `TokenUsage` 对齐的三类 token 单价。每项都是每百万 token 的价格，金额是 `Money` 的整数最小单位，币种是 `USD`，不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct TokenPrices {
    /// 不含缓存命中的输入 token 单价，每百万 token。
    pub input: Money,
    /// 每百万命中输入的单价。原始价为 0 表示未单列，按普通输入价计费。高于普通输入价时拒绝。
    pub cached_input: Money,
    /// 含推理 token 的输出 token 单价，每百万 token。
    pub output: Money,
}

impl TokenPrices {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(input: Money, cached_input: Money, output: Money) -> Self {
        Self {
            input,
            cached_input,
            output,
        }
    }
}

/// 官网价版本。查询键是（`platform`，`model`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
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

impl OfficialPriceVersion {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        id: OfficialPriceVersionId,
        platform: PlatformId,
        model: ModelId,
        prices: TokenPrices,
        effective_at: UnixMillis,
        origin: VersionOrigin,
    ) -> Self {
        Self {
            id,
            platform,
            model,
            prices,
            effective_at,
            origin,
        }
    }
}

/// 渠道折扣版本。查询键是（`channel`，`scope`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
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

impl DiscountVersion {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        id: DiscountVersionId,
        channel: ChannelId,
        scope: DiscountScope,
        ratio: DiscountRatio,
        effective_at: UnixMillis,
        origin: VersionOrigin,
    ) -> Self {
        Self {
            id,
            channel,
            scope,
            ratio,
            effective_at,
            origin,
        }
    }
}

/// 售价版本。查询键是（`channel`，`model`）。`cost` 是该渠道的进价，`selling` 是对外售价。
/// 售价约定每一项都是进价加百分之五；本契约不计算、不取整，由实现仓库在生成版本时写入。
/// 官网价版本和折扣版本只作来源追溯，不在这里相乘。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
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

impl SellingPriceVersion {
    /// 用调用方提供的字段构造记录，保持原值。
    /// `target` 依次为 `id`、`channel`、`model`。
    /// `prices` 依次为 `cost`、`selling`。
    /// `versions` 依次为 `official`、`discount`。
    #[must_use]
    pub fn new(
        target: (SellingPriceVersionId, ChannelId, ModelId),
        prices: (TokenPrices, TokenPrices),
        effective_at: UnixMillis,
        versions: (OfficialPriceVersionId, DiscountVersionId),
    ) -> Self {
        let (id, channel, model) = target;
        let (cost, selling) = prices;
        let (official, discount) = versions;
        Self {
            id,
            channel,
            model,
            cost,
            selling,
            effective_at,
            official,
            discount,
        }
    }
}

use kernel::model::Period;

/// 原始用量依据。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UsageSource {
    /// 可信供应商回执号。
    Supplier(String),
    /// 本地计量器版本。
    Meter(String),
    /// 断连估算器和词表版本，不能标为实测。
    Estimate(String),
}

/// 与原冻结唯一关联的用量快照。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UsageRecord {
    /// 原始冻结。
    pub reservation: PendingHold,
    /// 三类互斥数量。
    pub tokens: TokenUsage,
    /// 请求时刻的实际渠道价格。
    pub basis: PricingBasis,
    /// 计量依据。
    pub source: UsageSource,
}

impl UsageRecord {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        reservation: PendingHold,
        tokens: TokenUsage,
        basis: PricingBasis,
        source: UsageSource,
    ) -> Self {
        Self {
            reservation,
            tokens,
            basis,
            source,
        }
    }
}

/// 仅允许已授权的账户。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BillQuery {
    /// 账户。
    pub account: AccountId,
    /// 入账区间。
    pub period: Period,
    /// 同一范围的稳定游标。
    pub cursor: Option<String>,
    /// 正分页上限。
    pub limit: u32,
}

impl BillQuery {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        account: AccountId,
        period: Period,
        cursor: Option<String>,
        limit: u32,
    ) -> Self {
        Self {
            account,
            period,
            cursor,
            limit,
        }
    }
}

/// 核账视图，不能通过此接口修改分录。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BillPage {
    /// 账本分录。
    pub entries: Vec<Entry>,
    /// 末页为空。
    pub next: Option<String>,
}

impl BillPage {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(entries: Vec<Entry>, next: Option<String>) -> Self {
        Self { entries, next }
    }
}

/// 差额原因。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Difference {
    /// 无本地匹配。
    Unmatched,
    /// 重复回执。
    Duplicate,
    /// 币种不符。
    WrongCurrency,
    /// 金额差异。
    AmountMismatch,
    /// 借贷不平。
    Unbalanced,
    /// 冻结与余额不符。
    HoldMismatch,
    /// 缺证。
    MissingProof,
}

/// 核账对象按真实来源描述，不为未匹配的供应商账单捏造本地请求号。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReconcileTarget {
    /// 可定位的本地单据。
    Local(EntryRef),
    /// 尚未找到对应本地单据的供应商账单行。
    External(InvoiceLine),
    /// 已关联的双方凭证。
    Matched(EntryRef, InvoiceLine),
    /// 只能定位到账户币种的余额差异。
    Balance(kernel::model::Currency),
}

/// 单笔未决差异。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Discrepancy {
    /// 账户。
    pub account: AccountId,
    /// 差异来源。
    pub reference: ReconcileTarget,
    /// 分类。
    pub reason: Difference,
    /// 核账证据编号。
    pub evidence: String,
}

impl Discrepancy {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        account: AccountId,
        reference: ReconcileTarget,
        reason: Difference,
        evidence: String,
    ) -> Self {
        Self {
            account,
            reference,
            reason,
            evidence,
        }
    }
}

/// 外部账单行只读输入。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InvoiceLine {
    /// 渠道。
    pub channel: ChannelId,
    /// 最终单号。
    pub invoice: String,
    /// 单内行号。
    pub line: String,
    /// 上游尝试标识。
    pub trace: String,
    /// 实际采购金额。
    pub amount: Money,
    /// 业务发生时间。
    pub at: UnixMillis,
}

impl InvoiceLine {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        channel: ChannelId,
        invoice: String,
        line: String,
        trace: String,
        amount: Money,
        at: UnixMillis,
    ) -> Self {
        Self {
            channel,
            invoice,
            line,
            trace,
            amount,
            at,
        }
    }
}

/// 只允许精确匹配。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PriceTarget {
    /// 官网平台。
    pub platform: PlatformId,
    /// 实际渠道。
    pub channel: ChannelId,
    /// 官网模型。
    pub model: ModelId,
    /// 请求到达时刻。
    pub at: UnixMillis,
}

impl PriceTarget {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        platform: PlatformId,
        channel: ChannelId,
        model: ModelId,
        at: UnixMillis,
    ) -> Self {
        Self {
            platform,
            channel,
            model,
            at,
        }
    }
}

/// 交易快照来源。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PriceLineage {
    /// 原官网版本。
    pub official: OfficialPriceVersion,
    /// 适用折扣。
    pub discount: DiscountVersion,
    /// 销售及采购估价版本。
    pub selling: SellingPriceVersion,
    /// 已批准策略版本。
    pub policy: String,
}

impl PriceLineage {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        official: OfficialPriceVersion,
        discount: DiscountVersion,
        selling: SellingPriceVersion,
        policy: String,
    ) -> Self {
        Self {
            official,
            discount,
            selling,
            policy,
        }
    }
}

/// 待检查的来源，不能把缺失折扣视为采购事实。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PriceInput {
    /// 官网报价。
    Official(OfficialPriceVersion),
    /// 授权折扣。
    Discount(DiscountVersion),
}

/// 审核决定。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PriceReview {
    /// 接受候选。
    Accept,
    /// 拒绝并保留旧价。
    Reject,
}

/// 更新结果。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RefreshResult {
    /// 已发布。
    Published(SellingPriceVersionId),
    /// 版本无变化。
    Unchanged,
    /// 待审核单号。
    Pending(String),
}
