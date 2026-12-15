use billing::model::{HoldId, SellingPriceVersionId, TokenPrices, TokenUsage};
use kernel::model::{
    AccountId, ChannelId, CreditId, KeyId, ModelId, Money, Period, RequestId, SignedMoney,
    UnixMillis,
};

/// 入口类型不授予额外权限。
#[derive(Debug, Clone, PartialEq, Eq)]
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
pub struct PageRequest {
    /// 查询期间。
    pub period: Period,
    /// 原查询返回的游标。
    pub cursor: Option<String>,
    /// 有界正数。
    pub limit: u32,
}

/// 同一快照返回的数据页。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    /// 当前页。
    pub items: Vec<T>,
    /// 有后页时返回游标。
    pub next: Option<String>,
}

/// 两项同币种。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceView {
    /// 可用金额，保留负号。
    pub available: SignedMoney,
    /// 当前冻结额。
    pub held: Money,
}

/// 客户可见入账凭证。
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// 按账户及请求保留三类计量。
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// 禁止返回采购成本及供应商凭据。
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// 列表禁止携带明文和完整摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyView {
    /// 密钥号。
    pub key: KeyId,
    /// 显示前缀。
    pub prefix: String,
    /// 是否可用。
    pub active: bool,
}

/// 仅能返回允许披露的生效销售价。
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// 纠正动作必须使用原凭证。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// 补结已核实金额。
    Settle(Money),
    /// 仅释放可释放项。
    Release,
}

/// 待处理订单的账户和原始冻结不可替换。
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// 运营范围的非重复请求。
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// 限定运营授权范围。
#[derive(Debug, Clone, PartialEq, Eq)]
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
