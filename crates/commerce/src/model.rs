use billing::model::SellingPriceVersionId;
use kernel::model::{
    AccountId, ChannelId, Currency, ModelId, Money, Period, RequestId, SignedMoney, UnixMillis,
};

/// 按交易方向核对归属。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Party {
    /// 客户账户。
    Customer(AccountId),
    /// 供应商主体。
    Supplier(String),
}

/// 不可变合同版本。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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

impl Agreement {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        party: Party,
        version: String,
        currency: Currency,
        valid: Period,
        terms: String,
    ) -> Self {
        Self {
            party,
            version,
            currency,
            valid,
            terms,
        }
    }
}

/// 一笔已履约交易。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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

impl Trade {
    /// 按参数原值构造记录。
    /// `route` 依次为 `account`、`request`、`model`、`channel`。
    /// `terms` 依次为 `contract`、`price`、`service`。
    /// `receipt` 依次为 `amount`、`source`。
    #[must_use]
    pub fn new(
        route: (AccountId, RequestId, ModelId, ChannelId),
        terms: (Agreement, SellingPriceVersionId, Period),
        receipt: (Money, String),
    ) -> Self {
        let (account, request, model, channel) = route;
        let (contract, price, service) = terms;
        let (amount, source) = receipt;
        Self {
            account,
            request,
            model,
            channel,
            contract,
            price,
            service,
            amount,
            source,
        }
    }
}

/// 独立收付款凭据。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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

impl Voucher {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        party: Party,
        reference: String,
        amount: Money,
        at: UnixMillis,
        proof: String,
    ) -> Self {
        Self {
            party,
            reference,
            amount,
            at,
            proof,
        }
    }
}

/// 每张单据行只能归属一个生效批次。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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

impl SettlementBatch {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        supplier: String,
        batch: String,
        lines: Vec<InvoiceKey>,
        confirmation: Voucher,
    ) -> Self {
        Self {
            supplier,
            batch,
            lines,
            confirmation,
        }
    }
}

/// 单币种归集。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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
#[non_exhaustive]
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

impl Margin {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        sales: Money,
        estimate: Money,
        actual: Option<Money>,
        profit: Option<SignedMoney>,
        pending: u64,
    ) -> Self {
        Self {
            sales,
            estimate,
            actual,
            profit,
            pending,
        }
    }
}

/// 财务期间明细，金额均使用同一币种。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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

impl Statement {
    /// 按参数原值构造记录。
    /// `balances` 依次为 `opening`、`closing`、`change`。
    /// `collections` 依次为 `revenue`、`receivable`、`received`。
    /// `expenses` 依次为 `paid`、`refunds`、`payable`。
    #[must_use]
    pub fn new(
        balances: (SignedMoney, SignedMoney, SignedMoney),
        collections: (Money, Money, Money),
        expenses: (Money, Money, Money),
        unmatched: Vec<String>,
    ) -> Self {
        let (opening, closing, change) = balances;
        let (revenue, receivable, received) = collections;
        let (paid, refunds, payable) = expenses;
        Self {
            opening,
            closing,
            change,
            revenue,
            receivable,
            received,
            paid,
            refunds,
            payable,
            unmatched,
        }
    }
}

/// 仅声明技术准入边界，未批准时关闭。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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
#[non_exhaustive]
pub struct PolicyRef {
    /// 功能。
    pub scope: PolicyScope,
    /// 规则版本。
    pub version: String,
    /// 已批准的不可变记录号。
    pub approval: String,
}

impl PolicyRef {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(scope: PolicyScope, version: String, approval: String) -> Self {
        Self {
            scope,
            version,
            approval,
        }
    }
}

/// 不定义续期周期、宽限期或退款金额。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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

impl InvoiceKey {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(supplier: String, channel: ChannelId, invoice: String, line: String) -> Self {
        Self {
            supplier,
            channel,
            invoice,
            line,
        }
    }
}
