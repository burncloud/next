//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use commerce::errors::TradeError;
use commerce::model::*;
use kernel::model::*;

use commerce::ports::Book;

pub fn bind_contract<P: Book>(port: &P, party: Party, at: UnixMillis, currency: Currency) {
    fn check(_: impl core::future::Future<Output = Result<Agreement, TradeError>> + Send) {}
    check(port.contract(party, at, currency));
}

pub fn bind_sale<P: Book>(port: &P, trade: Trade) {
    fn check(_: impl core::future::Future<Output = Result<String, TradeError>> + Send) {}
    check(port.sale(trade));
}

pub fn bind_purchase<P: Book>(port: &P, trade: Trade) {
    fn check(_: impl core::future::Future<Output = Result<String, TradeError>> + Send) {}
    check(port.purchase(trade));
}

pub fn bind_credit_receipt<P: Book>(
    port: &P,
    account: AccountId,
    credit: CreditId,
    receipt: Voucher,
) {
    fn check(_: impl core::future::Future<Output = Result<(), TradeError>> + Send) {}
    check(port.credit_receipt(account, credit, receipt));
}

pub fn bind_advance<P: Book>(port: &P, voucher: Voucher) {
    fn check(_: impl core::future::Future<Output = Result<Money, TradeError>> + Send) {}
    check(port.advance(voucher));
}

pub fn bind_offset<P: Book>(
    port: &P,
    supplier: String,
    advance: String,
    invoice_line: InvoiceKey,
    amount: Money,
) {
    fn check(_: impl core::future::Future<Output = Result<Money, TradeError>> + Send) {}
    check(port.offset(supplier, advance, invoice_line, amount));
}

pub fn bind_payable<P: Book>(port: &P, supplier: String, currency: Currency, through: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Money, TradeError>> + Send) {}
    check(port.payable(supplier, currency, through));
}

pub fn bind_settlement<P: Book>(port: &P, batch: SettlementBatch) {
    fn check(_: impl core::future::Future<Output = Result<(), TradeError>> + Send) {}
    check(port.settlement(batch));
}

pub fn bind_actual_cost<P: Book>(
    port: &P,
    purchase: String,
    invoice_line: InvoiceKey,
    receipt: Voucher,
) {
    fn check(_: impl core::future::Future<Output = Result<(), TradeError>> + Send) {}
    check(port.actual_cost(purchase, invoice_line, receipt));
}

pub fn bind_margin<P: Book>(
    port: &P,
    account: AccountId,
    period: Period,
    currency: Currency,
    group: Grouping,
) {
    fn check(_: impl core::future::Future<Output = Result<Margin, TradeError>> + Send) {}
    check(port.margin(account, period, currency, group));
}

pub fn bind_statement<P: Book>(port: &P, party: Party, period: Period, currency: Currency) {
    fn check(_: impl core::future::Future<Output = Result<Statement, TradeError>> + Send) {}
    check(port.statement(party, period, currency));
}
use commerce::ports::CommercialGate;

pub fn bind_package<P: CommercialGate>(
    port: &P,
    policy: Option<PolicyRef>,
    account: AccountId,
    request: RequestId,
    units: u64,
) {
    fn check(_: impl core::future::Future<Output = Result<GateDecision, TradeError>> + Send) {}
    check(port.package(policy, account, request, units));
}

pub fn bind_subscription<P: CommercialGate>(
    port: &P,
    policy: Option<PolicyRef>,
    account: AccountId,
    subscription: String,
    notice: String,
    change: SubscriptionChange,
) {
    fn check(_: impl core::future::Future<Output = Result<GateDecision, TradeError>> + Send) {}
    check(port.subscription(policy, account, subscription, notice, change));
}

pub fn bind_payment<P: CommercialGate>(
    port: &P,
    policy: Option<PolicyRef>,
    original: String,
    notice: PaymentNotice,
) {
    fn check(_: impl core::future::Future<Output = Result<GateDecision, TradeError>> + Send) {}
    check(port.payment(policy, original, notice));
}

#[test]
fn unpriced_margin_is_not_zero_profit() {
    let zero = Money {
        currency: Currency::Usd,
        minor_units: 0,
    };
    let report = Margin {
        sales: zero,
        estimate: zero,
        actual: None,
        profit: None,
        pending: 1,
    };
    assert_ne!(report.actual, Some(zero));
    assert!(report.profit.is_none());
    assert_ne!(
        GateDecision::Disabled,
        GateDecision::Eligible("candidate".into())
    );
}

#[test]
fn supplier_line_keys_include_invoice_and_route() {
    let key = InvoiceKey {
        supplier: "s".into(),
        channel: ChannelId("a".into()),
        invoice: "2026-A".into(),
        line: "1".into(),
    };
    assert_ne!(
        key,
        InvoiceKey {
            invoice: "2026-B".into(),
            ..key.clone()
        }
    );
    assert_ne!(
        key,
        InvoiceKey {
            channel: ChannelId("b".into()),
            ..key.clone()
        }
    );
}
