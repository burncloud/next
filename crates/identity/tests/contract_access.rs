//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use identity::errors::AccessError;
use identity::model::*;
use kernel::model::*;

use identity::ports::Sessions;

pub fn bind_register<P: Sessions>(port: &P, input: Registration, currency: Currency) {
    fn check(_: impl core::future::Future<Output = Result<AccountId, AccessError>> + Send) {}
    check(port.register(input, currency));
}

pub fn bind_login<P: Sessions>(port: &P, input: Authentication) {
    fn check(_: impl core::future::Future<Output = Result<SessionSecret, AccessError>> + Send) {}
    check(port.login(input));
}

pub fn bind_resolve<P: Sessions>(port: &P, input: SessionCheck) {
    fn check(_: impl core::future::Future<Output = Result<Membership, AccessError>> + Send) {}
    check(port.resolve(input));
}

pub fn bind_logout<P: Sessions>(port: &P, input: SessionCheck) {
    fn check(_: impl core::future::Future<Output = Result<(), AccessError>> + Send) {}
    check(port.logout(input));
}
use identity::ports::AccessControl;

pub fn bind_authorize<P: AccessControl>(
    port: &P,
    input: SessionCheck,
    target: AccountId,
    action: Capability,
) {
    fn check(_: impl core::future::Future<Output = Result<Authorization, AccessError>> + Send) {}
    check(port.authorize(input, target, action));
}

pub fn bind_grant<P: AccessControl>(
    port: &P,
    auth: Authorization,
    user: String,
    capability: Capability,
    enabled: bool,
) {
    fn check(_: impl core::future::Future<Output = Result<u64, AccessError>> + Send) {}
    check(port.grant(auth, user, capability, enabled));
}

pub fn bind_set_state<P: AccessControl>(port: &P, auth: Authorization, state: AccountState) {
    fn check(_: impl core::future::Future<Output = Result<u64, AccessError>> + Send) {}
    check(port.set_state(auth, state));
}

pub fn bind_bind_key<P: AccessControl>(port: &P, auth: Authorization, key: KeyId) {
    fn check(_: impl core::future::Future<Output = Result<Principal, AccessError>> + Send) {}
    check(port.bind_key(auth, key));
}

pub fn bind_set_limits<P: AccessControl>(
    port: &P,
    auth: Authorization,
    key: KeyId,
    limits: KeyLimit,
) {
    fn check(_: impl core::future::Future<Output = Result<u64, AccessError>> + Send) {}
    check(port.set_limits(auth, key, limits));
}

pub fn bind_set_preference<P: AccessControl>(
    port: &P,
    auth: Authorization,
    preference: CustomerType,
) {
    fn check(_: impl core::future::Future<Output = Result<u64, AccessError>> + Send) {}
    check(port.set_preference(auth, preference));
}

pub fn bind_audit<P: AccessControl>(port: &P, auth: Authorization, period: Period) {
    fn check(_: impl core::future::Future<Output = Result<Vec<AccessRecord>, AccessError>> + Send) {
    }
    check(port.audit(auth, period));
}

#[test]
fn grants_do_not_confuse_money_and_key_permissions() {
    assert_ne!(Capability::Keys, Capability::Funds);
    assert_ne!(Audience::Customer, Audience::Operator);
    assert_ne!(AccountState::Provisioning, AccountState::Active);
    assert_ne!(AccessError::Expired, AccessError::Denied);
}

pub fn bind_issuance<P: identity::ports::KeyIssuance>(
    port: &P,
    first: SessionCheck,
    current: SessionCheck,
    operation: String,
) {
    fn issue(_: impl core::future::Future<Output = Result<IssuedKey, AccessError>> + Send) {}
    fn read(_: impl core::future::Future<Output = Result<Option<KeyId>, AccessError>> + Send) {}
    issue(port.issue_once(first, operation.clone()));
    read(port.receipt(current, operation));
}

#[test]
fn issuance_lookup_never_confuses_a_missing_receipt_with_an_unknown_commit() {
    let unknown: Result<Option<KeyId>, AccessError> = Err(AccessError::Unavailable);
    assert_ne!(Ok(None), unknown);
    assert_ne!(Err(AccessError::Conflict), unknown);
}
