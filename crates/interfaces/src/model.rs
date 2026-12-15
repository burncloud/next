use billing::model::{HoldId, SellingPriceVersionId, TokenPrices, TokenUsage};
use kernel::model::{
    AccountId, ChannelId, CreditId, KeyId, ModelId, Money, Period, RequestId, SignedMoney,
    UnixMillis,
};

/// 入口类型不授予额外权限。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntryPoint {
    /// 版本化接口。
    Http,
    /// 类型安全的客户端。
    RustSdk,
    /// 非交互命令行。
    Cli,
    /// 原生终端。
    Ratatui,
    /// 同源桌面浏览器，暂缓。
    Ratzilla,
    /// 独立桌面程序，暂缓。
    Desktop,
}

/// 单一能力的可用状态。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Support {
    /// 已开放。
    Enabled,
    /// 尚未启用。
    Disabled,
    /// 需另行批准。
    ApprovalRequired,
}

/// 游标绑定已授权账户和原始筛选条件。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PageRequest {
    /// 查询期间。
    pub period: Period,
    /// 原查询返回的游标。
    pub cursor: Option<String>,
    /// 有界正数。
    pub limit: u32,
}

impl PageRequest {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(period: Period, cursor: Option<String>, limit: u32) -> Self {
        Self {
            period,
            cursor,
            limit,
        }
    }
}

/// 同一快照返回的数据页。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Page<T> {
    /// 当前页。
    pub items: Vec<T>,
    /// 有后页时返回游标。
    pub next: Option<String>,
}

impl<T> Page<T> {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(items: Vec<T>, next: Option<String>) -> Self {
        Self { items, next }
    }
}

/// 两项同币种。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BalanceView {
    /// 可用金额，保留负号。
    pub available: SignedMoney,
    /// 当前冻结额。
    pub held: Money,
}

impl BalanceView {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(available: SignedMoney, held: Money) -> Self {
        Self { available, held }
    }
}

/// 客户可见入账凭证。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CreditView {
    /// 充值号。
    pub credit: CreditId,
    /// 入账时间。
    pub at: UnixMillis,
    /// 金额。
    pub amount: Money,
    /// 状态码。
    pub state: String,
}

impl CreditView {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(credit: CreditId, at: UnixMillis, amount: Money, state: String) -> Self {
        Self {
            credit,
            at,
            amount,
            state,
        }
    }
}

/// 按账户及请求保留三类计量。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UsageView {
    /// 请求。
    pub request: RequestId,
    /// 发生时刻。
    pub at: UnixMillis,
    /// 官方模型。
    pub model: ModelId,
    /// 缺失与真实零分开。
    pub tokens: Option<TokenUsage>,
    /// 是否估算。
    pub estimated: bool,
}

impl UsageView {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        request: RequestId,
        at: UnixMillis,
        model: ModelId,
        tokens: Option<TokenUsage>,
        estimated: bool,
    ) -> Self {
        Self {
            request,
            at,
            model,
            tokens,
            estimated,
        }
    }
}

/// 禁止返回采购成本及供应商凭据。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BillView {
    /// 请求。
    pub request: RequestId,
    /// 实收取的费用。
    pub charge: Money,
    /// 销售价版本。
    pub version: SellingPriceVersionId,
    /// 计价时间。
    pub at: UnixMillis,
}

impl BillView {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        request: RequestId,
        charge: Money,
        version: SellingPriceVersionId,
        at: UnixMillis,
    ) -> Self {
        Self {
            request,
            charge,
            version,
            at,
        }
    }
}

/// 列表禁止携带明文和完整摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyView {
    /// 密钥号。
    pub key: KeyId,
    /// 显示前缀。
    pub prefix: String,
    /// 是否可用。
    pub active: bool,
}

impl KeyView {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(key: KeyId, prefix: String, active: bool) -> Self {
        Self {
            key,
            prefix,
            active,
        }
    }
}

/// 仅能返回允许披露的生效销售价。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Offer {
    /// 官网名。
    pub model: ModelId,
    /// 版本。
    pub version: SellingPriceVersionId,
    /// 三类销售单价。
    pub prices: TokenPrices,
    /// 生效时刻。
    pub effective: UnixMillis,
}

impl Offer {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        model: ModelId,
        version: SellingPriceVersionId,
        prices: TokenPrices,
        effective: UnixMillis,
    ) -> Self {
        Self {
            model,
            version,
            prices,
            effective,
        }
    }
}

/// 纠正动作必须使用原凭证。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Resolution {
    /// 补结已核实金额。
    Settle(Money),
    /// 仅释放可释放项。
    Release,
}

/// 待处理订单的账户和原始冻结不可替换。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Case {
    /// 账户。
    pub account: AccountId,
    /// 请求。
    pub request: RequestId,
    /// 原冻结。
    pub hold: HoldId,
    /// 责任人。
    pub owner: Option<String>,
    /// 挂起类别。
    pub reason: String,
    /// 已知金额。
    pub confirmed: Option<Money>,
}

impl Case {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        account: AccountId,
        request: RequestId,
        hold: HoldId,
        owner: Option<String>,
        reason: String,
        confirmed: Option<Money>,
    ) -> Self {
        Self {
            account,
            request,
            hold,
            owner,
            reason,
            confirmed,
        }
    }
}

/// 运营范围的非重复请求。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Statistics {
    /// 请求量。
    pub requests: u64,
    /// 成功数。
    pub successes: u64,
    /// 有依据的三类数量。
    pub tokens: TokenUsage,
    /// 缺失计量笔数。
    pub missing: u64,
    /// 同币种已结算费用。
    pub charges: Money,
}

impl Statistics {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        requests: u64,
        successes: u64,
        tokens: TokenUsage,
        missing: u64,
        charges: Money,
    ) -> Self {
        Self {
            requests,
            successes,
            tokens,
            missing,
            charges,
        }
    }
}

/// 限定运营授权范围。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Filters {
    /// 账户。
    pub account: AccountId,
    /// 实际渠道。
    pub channel: Option<ChannelId>,
    /// 官方模型。
    pub model: Option<ModelId>,
    /// 时间范围。
    pub period: Period,
}

impl Filters {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        account: AccountId,
        channel: Option<ChannelId>,
        model: Option<ModelId>,
        period: Period,
    ) -> Self {
        Self {
            account,
            channel,
            model,
            period,
        }
    }
}
