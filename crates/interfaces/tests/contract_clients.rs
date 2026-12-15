//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use billing::model::PriceReview;
use identity::model::{
    AccountState, Authentication, Authorization, IssuedKey, Registration, SessionCheck,
    SessionSecret,
};
use interfaces::errors::InterfaceError;
use interfaces::model::*;
use kernel::model::*;
use operations::model::Status;
use supply::model::{Availability, ModelRoute};

use interfaces::ports::ClientSurface;

pub fn bind_support<P: ClientSurface>(port: &P, entry: EntryPoint) {
    fn check(_: impl core::future::Future<Output = Result<Support, InterfaceError>> + Send) {}
    check(port.support(entry));
}
use interfaces::ports::CustomerApi;

pub fn bind_register<P: CustomerApi>(port: &P, registration: Registration) {
    fn check(_: impl core::future::Future<Output = Result<AccountId, InterfaceError>> + Send) {}
    check(port.register(registration));
}

pub fn bind_login<P: CustomerApi>(port: &P, input: Authentication) {
    fn check(_: impl core::future::Future<Output = Result<SessionSecret, InterfaceError>> + Send) {}
    check(port.login(input));
}

pub fn bind_logout<P: CustomerApi>(port: &P, session: SessionCheck) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.logout(session));
}

pub fn bind_keys<P: CustomerApi>(port: &P, session: SessionCheck) {
    fn check(_: impl core::future::Future<Output = Result<Vec<KeyView>, InterfaceError>> + Send) {}
    check(port.keys(session));
}

pub fn bind_issue<P: CustomerApi>(port: &P, operation: String, session: SessionCheck) {
    fn check(_: impl core::future::Future<Output = Result<IssuedKey, InterfaceError>> + Send) {}
    check(port.issue(operation, session));
}

pub fn bind_deactivate<P: CustomerApi>(port: &P, session: SessionCheck, key: KeyId, revoke: bool) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.deactivate(session, key, revoke));
}

pub fn bind_balance<P: CustomerApi>(port: &P, session: SessionCheck, currency: Currency) {
    fn check(_: impl core::future::Future<Output = Result<BalanceView, InterfaceError>> + Send) {}
    check(port.balance(session, currency));
}

pub fn bind_credits<P: CustomerApi>(port: &P, session: SessionCheck, query: PageRequest) {
    fn check(
        _: impl core::future::Future<Output = Result<Page<CreditView>, InterfaceError>> + Send,
    ) {
    }
    check(port.credits(session, query));
}

pub fn bind_usage<P: CustomerApi>(port: &P, session: SessionCheck, query: PageRequest) {
    fn check(
        _: impl core::future::Future<Output = Result<Page<UsageView>, InterfaceError>> + Send,
    ) {
    }
    check(port.usage(session, query));
}

pub fn bind_bills<P: CustomerApi>(port: &P, session: SessionCheck, query: PageRequest) {
    fn check(_: impl core::future::Future<Output = Result<Page<BillView>, InterfaceError>> + Send) {
    }
    check(port.bills(session, query));
}

pub fn bind_models<P: CustomerApi>(port: &P, session: SessionCheck) {
    fn check(_: impl core::future::Future<Output = Result<Vec<ModelId>, InterfaceError>> + Send) {}
    check(port.models(session));
}

pub fn bind_prices<P: CustomerApi>(port: &P, session: SessionCheck, model: ModelId) {
    fn check(_: impl core::future::Future<Output = Result<Vec<Offer>, InterfaceError>> + Send) {}
    check(port.prices(session, model));
}

pub fn bind_preference<P: CustomerApi>(port: &P, session: SessionCheck, customer: CustomerType) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.preference(session, customer));
}
use interfaces::ports::OperatorApi;

pub fn bind_customer<P: OperatorApi>(port: &P, auth: Authorization, state: AccountState) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.customer(auth, state));
}

pub fn bind_channel<P: OperatorApi>(port: &P, auth: Authorization, channel: ChannelId) {
    fn check(_: impl core::future::Future<Output = Result<Availability, InterfaceError>> + Send) {}
    check(port.channel(auth, channel));
}

pub fn bind_listing<P: OperatorApi>(
    port: &P,
    auth: Authorization,
    route: ModelRoute,
    listed: bool,
) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.listing(auth, route, listed));
}

pub fn bind_review<P: OperatorApi>(
    port: &P,
    auth: Authorization,
    candidate: String,
    decision: PriceReview,
) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.review(auth, candidate, decision));
}

pub fn bind_credit<P: OperatorApi>(
    port: &P,
    auth: Authorization,
    credit: CreditId,
    amount: Money,
    approval: String,
) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.credit(auth, credit, amount, approval));
}

pub fn bind_cases<P: OperatorApi>(port: &P, auth: Authorization, query: PageRequest) {
    fn check(_: impl core::future::Future<Output = Result<Page<Case>, InterfaceError>> + Send) {}
    check(port.cases(auth, query));
}

pub fn bind_resolve<P: OperatorApi>(
    port: &P,
    auth: Authorization,
    order: Case,
    action: Resolution,
    approval: String,
) {
    fn check(_: impl core::future::Future<Output = Result<(), InterfaceError>> + Send) {}
    check(port.resolve(auth, order, action, approval));
}

pub fn bind_health<P: OperatorApi>(port: &P, auth: Authorization, query: PageRequest) {
    fn check(_: impl core::future::Future<Output = Result<Page<Status>, InterfaceError>> + Send) {}
    check(port.health(auth, query));
}

pub fn bind_statistics<P: OperatorApi>(
    port: &P,
    auth: Authorization,
    filters: Filters,
    currency: Currency,
) {
    fn check(_: impl core::future::Future<Output = Result<Statistics, InterfaceError>> + Send) {}
    check(port.statistics(auth, filters, currency));
}

#[test]
fn customer_view_preserves_debt_and_hidden_cost_boundary() {
    let view = BalanceView {
        available: SignedMoney {
            currency: Currency::Usd,
            minor_units: -1,
        },
        held: Money {
            currency: Currency::Usd,
            minor_units: 0,
        },
    };
    assert_eq!(view.available.minor_units, -1);
    assert_ne!(EntryPoint::Ratzilla, EntryPoint::Ratatui);
    assert_ne!(Support::Disabled, Support::Enabled);
}

pub fn bind_customer_state<P: OperatorApi>(port: &P, auth: Authorization) {
    fn check(_: impl core::future::Future<Output = Result<AccountState, InterfaceError>> + Send) {}
    check(port.customer_state(auth));
}

pub fn bind_issue_receipt<P: CustomerApi>(port: &P, operation: String, session: SessionCheck) {
    fn read(_: impl core::future::Future<Output = Result<Option<KeyId>, InterfaceError>> + Send) {}
    read(port.issue_receipt(operation, session));
}

#[test]
fn rate_limit_is_distinct_from_an_auth_failure_or_an_unknown_write() {
    for other in [
        InterfaceError::Unauthenticated,
        InterfaceError::Forbidden,
        InterfaceError::Conflict,
        InterfaceError::Unavailable,
    ] {
        assert_ne!(InterfaceError::RateLimited, other);
    }
}
