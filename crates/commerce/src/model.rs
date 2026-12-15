use billing::model::SellingPriceVersionId;
use kernel::model::{
    AccountId, ChannelId, Currency, ModelId, Money, Period, RequestId, SignedMoney, UnixMillis,
};

/// 按交易方向核对归属。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Party {
    /// 客户账户。
    Customer(AccountId),
    /// 供应商主体。
    Supplier(String),
}

/// 不可变合同版本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agreement {
    /// 签约方。
    pub party: Party,
    /// 版本号。
    pub version: String,
    /// 合同币种。
    pub currency: Currency,
    /// 有效区间。
    pub valid: Period,
    /// 受控条款引用。
    pub terms: String,
}

/// 一笔已履约交易。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    /// 账户。
    pub account: AccountId,
    /// 原请求。
    pub request: RequestId,
    /// 官网名。
    pub model: ModelId,
    /// 实际渠道。
    pub channel: ChannelId,
    /// 当时适用版本。
    pub contract: Agreement,
    /// 价格版本。
    pub price: SellingPriceVersionId,
    /// 服务区间。
    pub service: Period,
    /// 单币种金额。
    pub amount: Money,
    /// 原始单据唯一号。
    pub source: String,
}

/// 独立收付款凭据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voucher {
    /// 归属方。
    pub party: Party,
    /// 单据唯一号。
    pub reference: String,
    /// 有效金额。
    pub amount: Money,
    /// 业务时刻。
    pub at: UnixMillis,
    /// 可信回执引用。
    pub proof: String,
}

/// 每张单据行只能归属一个生效批次。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettlementBatch {
    /// 供应商。
    pub supplier: String,
    /// 批号。
    pub batch: String,
    /// 核准的采购明细号。
    pub lines: Vec<InvoiceKey>,
    /// 实际结算回单。
    pub confirmation: Voucher,
}

/// 单币种归集。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grouping {
    /// 本账户单请求。
    Request(RequestId),
    /// 官网模型。
    Model(ModelId),
    /// 实际渠道。
    Channel(ChannelId),
    /// 账户整体。
    Customer,
}

/// 缺少最终成本时不得确认实际毛利。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Margin {
    /// 确认销售额。
    pub sales: Money,
    /// 估算采购额。
    pub estimate: Money,
    /// 供应商最终成本。
    pub actual: Option<Money>,
    /// 已核实收入减实际成本。
    pub profit: Option<SignedMoney>,
    /// 未匹配行数。
    pub pending: u64,
}

/// 财务期间明细，金额均使用同一币种。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// 期初。
    pub opening: SignedMoney,
    /// 期末。
    pub closing: SignedMoney,
    /// 净变动。
    pub change: SignedMoney,
    /// 销售收入。
    pub revenue: Money,
    /// 应收。
    pub receivable: Money,
    /// 实收。
    pub received: Money,
    /// 已支付。
    pub paid: Money,
    /// 已退。
    pub refunds: Money,
    /// 待支付。
    pub payable: Money,
    /// 未核单号。
    pub unmatched: Vec<String>,
}

/// 仅声明技术准入边界，未批准时关闭。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyScope {
    /// 套餐。
    Package,
    /// 订阅。
    Subscription,
    /// 支付。
    Payment,
}

/// 服务端核验授权出处、版本和范围，引用本身不是审批。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyRef {
    /// 功能。
    pub scope: PolicyScope,
    /// 规则版本。
    pub version: String,
    /// 已批准的不可变记录号。
    pub approval: String,
}

/// 不定义续期周期、宽限期或退款金额。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubscriptionChange {
    /// 续期。
    Renew,
    /// 暂停。
    Pause,
    /// 取消。
    Cancel,
}

/// 经受信支付适配层核验后交付。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaymentNotice {
    /// 收款通知。
    Collected(Voucher),
    /// 冲正通知，需关联原收款。
    Reversal(Voucher),
    /// 仅进入人工复核。
    Review(String),
}

/// 默认禁止产生财务副作用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateDecision {
    /// 未获批准。
    Disabled,
    /// 仅技术校验通过的候选单号。
    Eligible(String),
    /// 待复核。
    Review(String),
}

/// 同一行号在不同发票下不是同一笔支出。金额及证明不属于幂等键，同键异值必须拒绝。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceKey {
    /// 供应主体。
    pub supplier: String,
    /// 实际服务渠道。
    pub channel: ChannelId,
    /// 供应商的账单编号。
    pub invoice: String,
    /// 发票内行号。
    pub line: String,
}
