use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use core::cell::Cell;

use identity::errors::{KeyLifecycleError, KeyLifecycleRejection};
use identity::model::{
    Admission, IssuedKey, KeyHash, KeyLimit, KeyPlaintext, KeyPrefix, Principal, RequestsPerMinute,
    StoredKey,
};
use identity::ports::{ApiKeys, KeyLifecycle, RateLimiter};
use kernel::model::{AccountId, KeyId, UnixMillis};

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
            account: AccountId(String::from("a")),
            key: KeyId(String::from("k")),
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
            account: AccountId(String::from("a")),
            key: KeyId(String::from("k")),
        })))
    );
    assert_eq!(
        poll_once(keys.limit(&KeyId(String::from("x")))),
        Some(Ok(None))
    );
    assert_eq!(
        poll_once(keys.limit(&KeyId(String::from("k")))),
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
    let key = KeyId(String::from("k"));
    let limit = RequestsPerMinute(2);
    let now = UnixMillis(1);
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
        poll_once(limiter.admit(&KeyId(String::new()), limit, now)),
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

struct Lifecycle {
    activity: Cell<Option<Activity>>,
}

fn lifecycle() -> Lifecycle {
    Lifecycle {
        activity: Cell::new(None),
    }
}

fn issued_key() -> IssuedKey {
    IssuedKey {
        key: KeyId(String::from("1")),
        plaintext: KeyPlaintext(String::from("k")),
        prefix: KeyPrefix(String::from("p")),
    }
}

fn principal() -> Principal {
    Principal {
        account: AccountId(String::from("a")),
        key: KeyId(String::from("1")),
    }
}

fn account() -> AccountId {
    AccountId(String::from("a"))
}

fn key_id() -> KeyId {
    KeyId(String::from("1"))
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
        self.activity.set(Some(Activity::Active));
        Ok(issued_key())
    }

    fn transition(&self, key: &KeyId, next: Activity) -> Result<(), KeyLifecycleError<()>> {
        if key.0 != "1" {
            return Err(denial(KeyLifecycleRejection::UnknownKey));
        }
        match self.activity.get() {
            Some(Activity::Active) => {
                self.activity.set(Some(next));
                Ok(())
            }
            Some(Activity::Disabled | Activity::Revoked) => {
                Err(denial(KeyLifecycleRejection::AlreadyInactive))
            }
            None => Err(denial(KeyLifecycleRejection::UnknownKey)),
        }
    }
}

impl ApiKeys for Lifecycle {
    type Error = ();

    fn authenticate(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Principal>, Self::Error>> + Send {
        let found = (key == "k" && self.activity.get() == Some(Activity::Active)).then(principal);
        core::future::ready(Ok(found))
    }

    fn limit(
        &self,
        key: &KeyId,
    ) -> impl Future<Output = Result<Option<KeyLimit>, Self::Error>> + Send {
        let limit = (key.0 == "1" && self.activity.get().is_some()).then_some(KeyLimit {
            spend: None,
            requests_per_minute: None,
        });
        core::future::ready(Ok(limit))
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
    assert_eq!(take(lifecycle().issue(&account())), Ok(issued_key()));
}

#[test]
fn revoke_then_authenticate_is_none() {
    let keys = lifecycle();
    assert_eq!(take(keys.issue(&account())), Ok(issued_key()));
    assert_eq!(take(keys.authenticate("k")), Ok(Some(principal())));
    assert_eq!(take(keys.revoke(&key_id())), Ok(()));
    assert_eq!(take(keys.authenticate("k")), Ok(None));
}

#[test]
fn disable_then_authenticate_is_none() {
    let keys = lifecycle();
    assert_eq!(take(keys.issue(&account())), Ok(issued_key()));
    assert_eq!(take(keys.authenticate("k")), Ok(Some(principal())));
    assert_eq!(take(keys.disable(&key_id())), Ok(()));
    assert_eq!(take(keys.authenticate("k")), Ok(None));
}

#[test]
fn unknown_account_cannot_issue() {
    let missing = AccountId(String::from("x"));
    assert_eq!(
        take(lifecycle().issue(&missing)),
        Err(denial(KeyLifecycleRejection::AccountUnavailable))
    );
}

#[test]
fn missing_key_is_rejected() {
    let keys = lifecycle();
    let missing = KeyId(String::from("x"));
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
    assert_eq!(take(revoked.issue(&account())), Ok(issued_key()));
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
    assert_eq!(take(disabled.issue(&account())), Ok(issued_key()));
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
fn stored_key_has_hash_not_plaintext() {
    let stored = StoredKey {
        key: KeyId(String::from("1")),
        hash: KeyHash(String::from("h")),
        prefix: KeyPrefix(String::from("p")),
    };
    assert_eq!(stored.hash.0, "h");
}
