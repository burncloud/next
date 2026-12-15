use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use core::cell::{Cell, RefCell};

use identity::errors::{KeyLifecycleError, KeyLifecycleRejection};
use identity::model::{
    Admission, IssuedKey, KeyLimit, KeyPlaintext, KeyPrefix, Principal, RequestsPerMinute,
};
use identity::ports::{ApiKeys, CustomerTypes, KeyLifecycle, RateLimiter};
use kernel::model::{AccountId, CustomerType, KeyId, UnixMillis};

fn poll_once<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

struct Stub;

impl ApiKeys for Stub {
    type Error = ();

    fn authenticate(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Principal>, Self::Error>> + Send {
        let principal = (key == "k").then(|| Principal {
            account: AccountId::new(String::from("a")),
            key: KeyId::new(String::from("k")),
        });
        core::future::ready(Ok(principal))
    }

    fn limit(
        &self,
        key: &KeyId,
    ) -> impl Future<Output = Result<Option<KeyLimit>, Self::Error>> + Send {
        let limit = (key.0 == "k").then_some(KeyLimit {
            spend: None,
            requests_per_minute: None,
        });
        core::future::ready(Ok(limit))
    }
}

#[test]
fn api_keys_are_async() {
    let keys = Stub;
    assert_eq!(poll_once(keys.authenticate("x")), Some(Ok(None)));
    assert_eq!(
        poll_once(keys.authenticate("k")),
        Some(Ok(Some(Principal {
            account: AccountId::new(String::from("a")),
            key: KeyId::new(String::from("k")),
        })))
    );
    assert_eq!(
        poll_once(keys.limit(&KeyId::new(String::from("x")))),
        Some(Ok(None))
    );
    assert_eq!(
        poll_once(keys.limit(&KeyId::new(String::from("k")))),
        Some(Ok(Some(KeyLimit {
            spend: None,
            requests_per_minute: None,
        })))
    );
}

struct Counter {
    admitted: Cell<u32>,
}

impl RateLimiter for Counter {
    type Error = ();

    fn admit(
        &self,
        key: &KeyId,
        limit: RequestsPerMinute,
        now: UnixMillis,
    ) -> impl Future<Output = Result<Admission, Self::Error>> + Send {
        let result = if key.0.is_empty() || now.0 == 0 {
            Err(())
        } else if self.admitted.get() < limit.0 {
            self.admitted.set(self.admitted.get() + 1);
            Ok(Admission::Allowed)
        } else {
            Ok(Admission::Throttled)
        };
        core::future::ready(result)
    }
}

#[test]
fn rate_limiter_is_async() {
    let limiter = Counter {
        admitted: Cell::new(0),
    };
    let key = KeyId::new(String::from("k"));
    let limit = RequestsPerMinute(2);
    let now = UnixMillis::new(1);
    assert_eq!(
        poll_once(limiter.admit(&key, limit, now)),
        Some(Ok(Admission::Allowed))
    );
    assert_eq!(
        poll_once(limiter.admit(&key, limit, now)),
        Some(Ok(Admission::Allowed))
    );
    assert_eq!(
        poll_once(limiter.admit(&key, limit, now)),
        Some(Ok(Admission::Throttled))
    );
    assert_eq!(limiter.admitted.get(), 2);
    assert_eq!(
        poll_once(limiter.admit(&KeyId::new(String::new()), limit, now)),
        Some(Err(()))
    );
    assert_eq!(limiter.admitted.get(), 2);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Activity {
    Active,
    Disabled,
    Revoked,
}

struct Record {
    key: KeyId,
    plaintext: String,
    activity: Activity,
}

struct Lifecycle {
    next: Cell<u32>,
    records: RefCell<Vec<Record>>,
}

fn lifecycle() -> Lifecycle {
    Lifecycle {
        next: Cell::new(0),
        records: RefCell::new(Vec::new()),
    }
}

fn issued_for(id: u32) -> IssuedKey {
    let plaintext = if id == 1 {
        String::from("k")
    } else {
        format!("k{id}")
    };
    IssuedKey {
        key: KeyId::new(id.to_string()),
        plaintext: KeyPlaintext(plaintext),
        prefix: KeyPrefix(String::from("p")),
    }
}

fn principal_for(id: u32) -> Principal {
    Principal {
        account: AccountId::new(String::from("a")),
        key: KeyId::new(id.to_string()),
    }
}

fn account() -> AccountId {
    AccountId::new(String::from("a"))
}

fn key_id() -> KeyId {
    KeyId::new(String::from("1"))
}

fn denial(reason: KeyLifecycleRejection) -> KeyLifecycleError<()> {
    KeyLifecycleError::Rejected(reason)
}

fn take<T>(future: impl Future<Output = T>) -> T {
    poll_once(future).unwrap()
}

impl Lifecycle {
    fn issue_now(&self, account: &AccountId) -> Result<IssuedKey, KeyLifecycleError<()>> {
        if account.0 != "a" {
            return Err(denial(KeyLifecycleRejection::AccountUnavailable));
        }
        let Some(id) = self.next.get().checked_add(1) else {
            return Err(KeyLifecycleError::Storage(()));
        };
        self.next.set(id);
        let issued = issued_for(id);
        let Ok(mut records) = self.records.try_borrow_mut() else {
            return Err(KeyLifecycleError::Storage(()));
        };
        records.push(Record {
            key: issued.key.clone(),
            plaintext: issued.plaintext.0.clone(),
            activity: Activity::Active,
        });
        Ok(issued)
    }

    fn transition(&self, key: &KeyId, next: Activity) -> Result<(), KeyLifecycleError<()>> {
        let Ok(mut records) = self.records.try_borrow_mut() else {
            return Err(KeyLifecycleError::Storage(()));
        };
        let Some(record) = records.iter_mut().find(|record| record.key == *key) else {
            return Err(denial(KeyLifecycleRejection::UnknownKey));
        };
        if record.activity != Activity::Active {
            return Err(denial(KeyLifecycleRejection::AlreadyInactive));
        }
        record.activity = next;
        Ok(())
    }
}

impl ApiKeys for Lifecycle {
    type Error = ();

    fn authenticate(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Principal>, Self::Error>> + Send {
        let result = match self.records.try_borrow() {
            Ok(records) => {
                let found = records.iter().find_map(|record| {
                    (record.plaintext == key && record.activity == Activity::Active).then(|| {
                        Principal {
                            account: AccountId::new(String::from("a")),
                            key: record.key.clone(),
                        }
                    })
                });
                Ok(found)
            }
            Err(_) => Err(()),
        };
        core::future::ready(result)
    }

    fn limit(
        &self,
        key: &KeyId,
    ) -> impl Future<Output = Result<Option<KeyLimit>, Self::Error>> + Send {
        let result = match self.records.try_borrow() {
            Ok(records) => {
                let limit = records
                    .iter()
                    .any(|record| record.key == *key)
                    .then_some(KeyLimit {
                        spend: None,
                        requests_per_minute: None,
                    });
                Ok(limit)
            }
            Err(_) => Err(()),
        };
        core::future::ready(result)
    }
}

impl KeyLifecycle for Lifecycle {
    type Error = ();

    fn issue(
        &self,
        account: &AccountId,
    ) -> impl Future<Output = Result<IssuedKey, KeyLifecycleError<Self::Error>>> + Send {
        core::future::ready(self.issue_now(account))
    }

    fn revoke(
        &self,
        key: &KeyId,
    ) -> impl Future<Output = Result<(), KeyLifecycleError<Self::Error>>> + Send {
        core::future::ready(self.transition(key, Activity::Revoked))
    }

    fn disable(
        &self,
        key: &KeyId,
    ) -> impl Future<Output = Result<(), KeyLifecycleError<Self::Error>>> + Send {
        core::future::ready(self.transition(key, Activity::Disabled))
    }
}

#[test]
fn issue_returns_key_and_plaintext() {
    assert!(take(lifecycle().issue(&account())) == Ok(issued_for(1)));
}

#[test]
fn revoke_then_authenticate_is_none() {
    let keys = lifecycle();
    assert!(take(keys.issue(&account())) == Ok(issued_for(1)));
    assert_eq!(take(keys.authenticate("k")), Ok(Some(principal_for(1))));
    assert_eq!(take(keys.revoke(&key_id())), Ok(()));
    assert_eq!(take(keys.authenticate("k")), Ok(None));
}

#[test]
fn disable_then_authenticate_is_none() {
    let keys = lifecycle();
    assert!(take(keys.issue(&account())) == Ok(issued_for(1)));
    assert_eq!(take(keys.authenticate("k")), Ok(Some(principal_for(1))));
    assert_eq!(take(keys.disable(&key_id())), Ok(()));
    assert_eq!(take(keys.authenticate("k")), Ok(None));
}

#[test]
fn unknown_account_cannot_issue() {
    let missing = AccountId::new(String::from("x"));
    assert!(
        take(lifecycle().issue(&missing)) == Err(denial(KeyLifecycleRejection::AccountUnavailable))
    );
}

#[test]
fn missing_key_is_rejected() {
    let keys = lifecycle();
    let missing = KeyId::new(String::from("x"));
    assert_eq!(
        take(keys.revoke(&missing)),
        Err(denial(KeyLifecycleRejection::UnknownKey))
    );
    assert_eq!(
        take(keys.disable(&missing)),
        Err(denial(KeyLifecycleRejection::UnknownKey))
    );
}

#[test]
fn repeat_revoke_or_disable_is_rejected() {
    let revoked = lifecycle();
    assert!(take(revoked.issue(&account())) == Ok(issued_for(1)));
    assert_eq!(take(revoked.revoke(&key_id())), Ok(()));
    assert_eq!(
        take(revoked.revoke(&key_id())),
        Err(denial(KeyLifecycleRejection::AlreadyInactive))
    );
    assert_eq!(
        take(revoked.disable(&key_id())),
        Err(denial(KeyLifecycleRejection::AlreadyInactive))
    );
    let disabled = lifecycle();
    assert!(take(disabled.issue(&account())) == Ok(issued_for(1)));
    assert_eq!(take(disabled.disable(&key_id())), Ok(()));
    assert_eq!(
        take(disabled.disable(&key_id())),
        Err(denial(KeyLifecycleRejection::AlreadyInactive))
    );
    assert_eq!(
        take(disabled.revoke(&key_id())),
        Err(denial(KeyLifecycleRejection::AlreadyInactive))
    );
}

#[test]
fn reissue_keeps_revoked_key_dead() {
    let keys = lifecycle();
    assert!(take(keys.issue(&account())) == Ok(issued_for(1)));
    assert_eq!(take(keys.revoke(&key_id())), Ok(()));
    assert!(take(keys.issue(&account())) == Ok(issued_for(2)));
    assert_eq!(
        take(keys.revoke(&key_id())),
        Err(denial(KeyLifecycleRejection::AlreadyInactive))
    );
    assert_eq!(take(keys.authenticate("k")), Ok(None));
    assert_eq!(take(keys.authenticate("k2")), Ok(Some(principal_for(2))));
}

struct Settings;

impl CustomerTypes for Settings {
    type Error = ();

    fn customer_type(
        &self,
        account: &AccountId,
    ) -> impl Future<Output = Result<CustomerType, Self::Error>> + Send {
        core::future::ready(match account.0.as_str() {
            "cheap" => Ok(CustomerType::Cheapest),
            "quality" => Ok(CustomerType::Quality),
            "broken" => Err(()),
            _ => Ok(CustomerType::Stable),
        })
    }
}

#[test]
fn customer_type_is_per_account_and_defaults_to_stable() {
    let read = |name: &str| poll_once(Settings.customer_type(&AccountId::new(String::from(name))));
    assert_eq!(read("cheap"), Some(Ok(CustomerType::Cheapest)));
    assert_eq!(read("quality"), Some(Ok(CustomerType::Quality)));
    assert_eq!(read("unset"), Some(Ok(CustomerType::Stable)));
    assert_eq!(read("broken"), Some(Err(())));
}
