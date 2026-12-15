//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use billing::errors::AccountingError;
use billing::model::*;
use kernel::model::*;

use billing::ports::Statements;

pub fn bind_record_usage<P: Statements>(port: &P, reading: UsageRecord) {
    fn check(_: impl core::future::Future<Output = Result<(), AccountingError>> + Send) {}
    check(port.record_usage(reading));
}

pub fn bind_usage<P: Statements>(port: &P, account: AccountId, request: RequestId) {
    fn check(_: impl core::future::Future<Output = Result<UsageRecord, AccountingError>> + Send) {}
    check(port.usage(account, request));
}

pub fn bind_entries<P: Statements>(port: &P, query: BillQuery) {
    fn check(_: impl core::future::Future<Output = Result<BillPage, AccountingError>> + Send) {}
    check(port.entries(query));
}

pub fn bind_trace<P: Statements>(port: &P, account: AccountId, request: RequestId) {
    fn check(_: impl core::future::Future<Output = Result<PriceLineage, AccountingError>> + Send) {}
    check(port.trace(account, request));
}

pub fn bind_reconcile<P: Statements>(
    port: &P,
    account: AccountId,
    currency: Currency,
    period: Period,
) {
    fn check(
        _: impl core::future::Future<Output = Result<Vec<Discrepancy>, AccountingError>> + Send,
    ) {
    }
    check(port.reconcile(account, currency, period));
}

pub fn bind_match_invoice<P: Statements>(port: &P, account: AccountId, invoice: Vec<InvoiceLine>) {
    fn check(
        _: impl core::future::Future<Output = Result<Vec<Discrepancy>, AccountingError>> + Send,
    ) {
    }
    check(port.match_invoice(account, invoice));
}
use billing::ports::PricePublication;

pub fn bind_official<P: PricePublication>(
    port: &P,
    platform: PlatformId,
    model: ModelId,
    at: UnixMillis,
) {
    fn check(
        _: impl core::future::Future<Output = Result<OfficialPriceVersion, AccountingError>> + Send,
    ) {
    }
    check(port.official(platform, model, at));
}

pub fn bind_discount<P: PricePublication>(
    port: &P,
    channel: ChannelId,
    scope: DiscountScope,
    at: UnixMillis,
) {
    fn check(
        _: impl core::future::Future<Output = Result<DiscountVersion, AccountingError>> + Send,
    ) {
    }
    check(port.discount(channel, scope, at));
}

pub fn bind_calculate<P: PricePublication>(
    port: &P,
    target: PriceTarget,
    official: OfficialPriceVersion,
    discount: DiscountVersion,
    policy: String,
) {
    fn check(_: impl core::future::Future<Output = Result<PriceLineage, AccountingError>> + Send) {}
    check(port.calculate(target, official, discount, policy));
}

pub fn bind_refresh<P: PricePublication>(port: &P, target: PriceTarget, candidate: PriceInput) {
    fn check(_: impl core::future::Future<Output = Result<RefreshResult, AccountingError>> + Send) {
    }
    check(port.refresh(target, candidate));
}

pub fn bind_review<P: PricePublication>(
    port: &P,
    pending: String,
    actor: String,
    decision: PriceReview,
    at: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<RefreshResult, AccountingError>> + Send) {
    }
    check(port.review(pending, actor, decision, at));
}

pub fn bind_at<P: PricePublication>(port: &P, target: PriceTarget) {
    fn check(_: impl core::future::Future<Output = Result<PriceLineage, AccountingError>> + Send) {}
    check(port.at(target));
}

#[test]
fn review_and_invoice_outcomes_preserve_uncertainty() {
    assert_ne!(RefreshResult::Pending("p".into()), RefreshResult::Unchanged);
    assert_ne!(
        UsageSource::Estimate("a".into()),
        UsageSource::Meter("a".into())
    );
    assert_ne!(Difference::MissingProof, Difference::AmountMismatch);
    assert_eq!(DEFAULT_USD_OVERDRAFT_LIMIT, 5_000_000_000);
}

#[test]
fn unmatched_invoice_needs_no_invented_local_reference() {
    let external = InvoiceLine {
        channel: ChannelId("channel".into()),
        invoice: "invoice".into(),
        line: "1".into(),
        trace: "unknown".into(),
        amount: Money {
            currency: Currency::Usd,
            minor_units: 7,
        },
        at: UnixMillis(100),
    };
    let mismatch = Discrepancy {
        account: AccountId("scope".into()),
        reference: ReconcileTarget::External(external.clone()),
        reason: Difference::Unmatched,
        evidence: "report".into(),
    };
    assert_eq!(mismatch.reference, ReconcileTarget::External(external));
    assert_ne!(mismatch.reference, ReconcileTarget::Balance(Currency::Usd));
}
