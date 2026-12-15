use crate::errors::TradeError;
use crate::model::{
    Agreement, GateDecision, Grouping, InvoiceKey, Margin, Party, PaymentNotice, PolicyRef,
    SettlementBatch, Statement, SubscriptionChange, Trade, Voucher,
};
use kernel::model::{AccountId, CreditId, Currency, Money, Period, RequestId, UnixMillis};

/// 每次导入必须核验经办授权、单据来源及币种，原始记录只追加。相同单据重放不重复确认。
pub trait Book {
    /// 在发生时刻精确命中唯一合同，重叠或过期拒绝。修订不得覆盖历史版本。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn contract(
        &self,
        party: Party,
        at: UnixMillis,
        currency: Currency,
    ) -> impl core::future::Future<Output = Result<Agreement, TradeError>> + Send;
    /// 客户订单绑定账户、合同、价格和服务期。核验账本收入后才确认，充值不得计销售额。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn sale(
        &self,
        trade: Trade,
    ) -> impl core::future::Future<Output = Result<String, TradeError>> + Send;
    /// 匹配供应商、实际渠道、服务期间和采购合同。估算单不得直接确认实际成本。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn purchase(
        &self,
        trade: Trade,
    ) -> impl core::future::Future<Output = Result<String, TradeError>> + Send;
    /// 只勾稽原充值和真实收款，错户、异额或重复关联拒绝，不执行二次充值。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn credit_receipt(
        &self,
        account: AccountId,
        credit: CreditId,
        receipt: Voucher,
    ) -> impl core::future::Future<Output = Result<(), TradeError>> + Send;
    /// 预付款凭回单唯一入账，返回未冲抵余额。不能当作实际消耗。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn advance(
        &self,
        voucher: Voucher,
    ) -> impl core::future::Future<Output = Result<Money, TradeError>> + Send;
    /// 只对同一供应商、同币种的已核发票冲抵，原子检查余额，按预付与完整发票键去重，拒绝同键异额和跨主体冲抵。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn offset(
        &self,
        supplier: String,
        advance: String,
        invoice_line: InvoiceKey,
        amount: Money,
    ) -> impl core::future::Future<Output = Result<Money, TradeError>> + Send;
    /// 截至指定时刻汇总已核应付，扣除已付和预付冲抵，未核行除外。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn payable(
        &self,
        supplier: String,
        currency: Currency,
        through: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Money, TradeError>> + Send;
    /// 核对收款主体、行归属和总额，重复回单不重复支付。此接口记录已发生的付款，不发起汇款。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn settlement(
        &self,
        batch: SettlementBatch,
    ) -> impl core::future::Future<Output = Result<(), TradeError>> + Send;
    /// 完整发票键唯一归属原采购，复核供应商、渠道及金额，拒绝同键异值。不得以版本进价替代，失败尝试单独核对。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn actual_cost(
        &self,
        purchase: String,
        invoice_line: InvoiceKey,
        receipt: Voucher,
    ) -> impl core::future::Future<Output = Result<(), TradeError>> + Send;
    /// 同一租户、币种、维度和区间求和，所有金额运算检查溢出。未核成本不得当零。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn margin(
        &self,
        account: AccountId,
        period: Period,
        currency: Currency,
        group: Grouping,
    ) -> impl core::future::Future<Output = Result<Margin, TradeError>> + Send;
    /// 逐笔对照销售、采购、收款与付款。期初加净变动必须等于期末，待核单据逐笔列出。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn statement(
        &self,
        party: Party,
        period: Period,
        currency: Currency,
    ) -> impl core::future::Future<Output = Result<Statement, TradeError>> + Send;
}

/// 暂缓业务只提供候选校验，不扣减、不续费、不入账。没有批准规则时拒绝或返回关闭。
pub trait CommercialGate {
    /// 仅检查套餐申请。核验适用期、抵扣顺序、超额和退款策略。未知规则不得假定最后一份额度可用。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn package(
        &self,
        policy: Option<PolicyRef>,
        account: AccountId,
        request: RequestId,
        units: u64,
    ) -> impl core::future::Future<Output = Result<GateDecision, TradeError>> + Send;
    /// 核验原订阅、通知唯一号和获批生命周期。重复通知不可产生第二份候选。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn subscription(
        &self,
        policy: Option<PolicyRef>,
        account: AccountId,
        subscription: String,
        notice: String,
        change: SubscriptionChange,
    ) -> impl core::future::Future<Output = Result<GateDecision, TradeError>> + Send;
    /// 核验签名、渠道回执、原单、币种和金额。重放不得重复入账，冲正只引用原单，异常送审。
    ///
    /// # Errors
    /// 违反上述条件返回 `TradeError`，无法确认结果时不得当作成功。
    fn payment(
        &self,
        policy: Option<PolicyRef>,
        original: String,
        notice: PaymentNotice,
    ) -> impl core::future::Future<Output = Result<GateDecision, TradeError>> + Send;
}
