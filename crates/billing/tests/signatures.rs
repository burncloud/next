use core::cell::RefCell;
use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use kernel::model::{
    AccountId, ChannelId, CreditId, Currency, CustomerType, KeyId, ModelId, Money, PlatformId,
    RequestId, SignedMoney, UnixMillis,
};

use billing::errors::{
    BillingRejection, FundingError, FundingRejection, PriceVersionError, PriceVersionRejection,
    WalletError,
};
use billing::model::{
    Credited, Direction, DiscountRatio, DiscountScope, DiscountVersion, DiscountVersionId, Entry,
    EntryRef, HoldId, KeyCap, LedgerAccount, ModelUsage, OfficialPriceVersion,
    OfficialPriceVersionId, Opened, PendingHold, PricingBasis, SellingPriceVersion,
    SellingPriceVersionId, TokenPrices, TokenUsage, VersionOrigin, DEFAULT_USD_OVERDRAFT_LIMIT,
};
use billing::ports::{Funding, Ledger, PriceVersions, Pricing, Wallet};

struct Stub;

impl Pricing for Stub {
    type Usage = ModelUsage;
    type Error = ();

    fn price(&self, usage: &Self::Usage) -> Result<Money, Self::Error> {
        if usage.model.0.is_empty() {
            return Err(());
        }
        Ok(Money::new(
            Currency::Usd,
            usage.tokens.input_tokens
                + usage.tokens.cached_input_tokens
                + usage.tokens.output_tokens,
        ))
    }
}

impl Wallet for Stub {
    type Error = ();

    fn balance(
        &self,
        _account: &AccountId,
        _currency: Currency,
    ) -> impl Future<Output = Result<SignedMoney, WalletError<Self::Error>>> + Send {
        core::future::pending()
    }

    fn hold(
        &self,
        _account: &AccountId,
        _request: &RequestId,
        _key: &KeyId,
        _cap: Option<KeyCap>,
        _amount: Money,
    ) -> impl Future<Output = Result<HoldId, WalletError<Self::Error>>> + Send {
        core::future::pending()
    }

    fn settle(
        &self,
        _account: &AccountId,
        _request: &RequestId,
        _hold: &HoldId,
        _amount: Money,
        _basis: &PricingBasis,
    ) -> impl Future<Output = Result<(), WalletError<Self::Error>>> + Send {
        core::future::pending()
    }

    fn release(
        &self,
        _account: &AccountId,
        _request: &RequestId,
        _hold: &HoldId,
    ) -> impl Future<Output = Result<(), WalletError<Self::Error>>> + Send {
        core::future::pending()
    }

    fn held(
        &self,
        _account: &AccountId,
        _request: &RequestId,
    ) -> impl Future<Output = Result<Money, WalletError<Self::Error>>> + Send {
        core::future::pending()
    }

    fn spent(
        &self,
        _key: &KeyId,
        _currency: Currency,
        _since: UnixMillis,
    ) -> impl Future<Output = Result<Money, WalletError<Self::Error>>> + Send {
        core::future::pending()
    }

    fn open_holds_created_before(
        &self,
        cutoff: UnixMillis,
    ) -> impl Future<Output = Result<Vec<PendingHold>, WalletError<Self::Error>>> + Send {
        let pending = sample_pending();
        let listed = if pending.created_at < cutoff {
            vec![pending]
        } else {
            Vec::new()
        };
        core::future::ready(Ok(listed))
    }
}

impl Ledger for Stub {
    type Error = ();

    fn record(
        &self,
        _entries: &[Entry],
    ) -> impl Future<Output = Result<(), WalletError<Self::Error>>> + Send {
        core::future::pending()
    }
}

fn drive(future: impl Future + Send) {
    let mut future = pin!(future);
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    let _polled = future.as_mut().poll(&mut context);
}

fn take_ready<T>(future: impl Future<Output = T> + Send) -> Option<T> {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

fn ready<T: PartialEq + core::fmt::Debug>(future: impl Future<Output = T>, expected: T) {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(future.as_mut().poll(&mut context), Poll::Ready(expected));
}

fn rejection_code(reason: BillingRejection) -> u8 {
    match reason {
        BillingRejection::InsufficientBalance => 0,
        BillingRejection::DuplicateRequest => 1,
        BillingRejection::LimitExceeded => 2,
        BillingRejection::CurrencyMismatch => 3,
        BillingRejection::HoldNotFound => 4,
        BillingRejection::OverdraftLimitExceeded => 5,
        BillingRejection::AlreadySettled => 6,
        BillingRejection::AlreadyReleased => 7,
        BillingRejection::Unbalanced => 8,
        BillingRejection::Overflow => 9,
        BillingRejection::HoldMismatch => 10,
        BillingRejection::UnsupportedCurrency => 11,
        _ => panic!("unrecognized contract variant"),
    }
}

#[test]
fn wallet_ledger_and_pricing_signatures_are_usable() {
    let wallet = Stub;
    let account = AccountId::new(String::new());
    let request = RequestId::new(String::new());
    let key = KeyId::new(String::new());
    let amount = Money::new(Currency::Usd, 0);
    let cap = KeyCap::new(UnixMillis::new(0), amount);
    let hold = HoldId::new(String::from("owned"));
    drive(wallet.balance(&account, Currency::Usd));
    drive(wallet.hold(&account, &request, &key, Some(cap), amount));
    drive(wallet.settle(&account, &request, &hold, amount, &basis("ch-a", 1)));
    drive(wallet.release(&account, &request, &hold));
    drive(wallet.held(&account, &request));
    drive(wallet.spent(&key, Currency::Usd, UnixMillis::new(0)));
    drive(wallet.open_holds_created_before(UnixMillis::new(0)));
    drive(Ledger::record(&wallet, &[]));
    let usage = ModelUsage::new(
        ModelId::new(String::from("gpt-4o-mini")),
        TokenUsage::new(1, 2, 4),
    );
    assert_eq!(
        Pricing::price(&wallet, &usage),
        Ok(Money::new(Currency::Usd, 7))
    );
    let unpriced = {
        let mut updated = usage;
        updated.model = ModelId::new(String::new());
        updated
    };
    assert_eq!(Pricing::price(&wallet, &unpriced), Err(()));
    assert_ne!(
        ModelId::new(String::from("gpt-4o")),
        ModelId::new(String::from("GPT-4o"))
    );
    assert_eq!(rejection_code(BillingRejection::DuplicateRequest), 1);
    assert_eq!(rejection_code(BillingRejection::OverdraftLimitExceeded), 5);
    assert_eq!(rejection_code(BillingRejection::HoldMismatch), 10);
    assert_eq!(rejection_code(BillingRejection::UnsupportedCurrency), 11);
    assert_eq!(DEFAULT_USD_OVERDRAFT_LIMIT, 5_000_000_000);
    let negative = SignedMoney::new(Currency::Usd, -5_000_000_000);
    assert_eq!(negative.minor_units, -5_000_000_000);
    assert_ne!(
        BillingRejection::UnsupportedCurrency,
        BillingRejection::CurrencyMismatch
    );
    assert_ne!(
        BillingRejection::UnsupportedCurrency,
        BillingRejection::Overflow
    );
    assert_ne!(
        BillingRejection::HoldMismatch,
        BillingRejection::HoldNotFound
    );
    assert_ne!(
        BillingRejection::HoldMismatch,
        BillingRejection::AlreadyReleased
    );
    assert_ne!(
        BillingRejection::HoldMismatch,
        BillingRejection::AlreadySettled
    );
    assert_ne!(hold, HoldId::new(String::from("other")));
    assert!(matches!(
        WalletError::<()>::Rejected(BillingRejection::HoldNotFound),
        WalletError::Rejected(BillingRejection::HoldNotFound)
    ));
    assert!(matches!(
        WalletError::<()>::Storage(()),
        WalletError::Storage(())
    ));
}

fn ledger_account_code(account: &LedgerAccount) -> u8 {
    match account {
        LedgerAccount::Available(_) => 0,
        LedgerAccount::Held(_) => 1,
        LedgerAccount::Revenue => 2,
        LedgerAccount::Funding => 3,
        _ => panic!("unrecognized ledger account"),
    }
}

fn reference_code(reference: &EntryRef) -> u8 {
    match reference {
        EntryRef::Request(_) => 0,
        EntryRef::Credit(_) => 1,
        _ => panic!("unrecognized contract variant"),
    }
}

#[test]
fn credit_debits_funding_and_credits_available() {
    let amount = Money::new(Currency::Usd, 500);
    let customer = AccountId::new(String::from("a"));
    let funding = Entry::new(
        EntryRef::Credit(CreditId::new(String::from("c-1"))),
        LedgerAccount::Funding,
        None,
        Direction::Debit,
        amount,
        UnixMillis::new(1),
        None,
    );
    let available = {
        let mut updated = funding.clone();
        updated.account = LedgerAccount::Available(customer.clone());
        updated.direction = Direction::Credit;
        updated
    };
    assert_eq!(ledger_account_code(&funding.account), 3);
    assert_eq!(ledger_account_code(&available.account), 0);
    assert_ne!(funding.account, LedgerAccount::Revenue);
    assert_ne!(funding.account, LedgerAccount::Available(customer));
    assert_eq!(reference_code(&funding.reference), 1);
    assert_eq!(funding.reference, available.reference);
    assert_eq!(funding.amount, available.amount);
    assert_ne!(funding.direction, available.direction);
    drive(Ledger::record(&Stub, &[funding, available]));
}

struct Posted {
    account: AccountId,
    currency: Currency,
    credit: CreditId,
    amount: Money,
}

struct Funds {
    opened: RefCell<Vec<(AccountId, Currency)>>,
    posted: RefCell<Vec<Posted>>,
}

const fn accepts_currency(currency: Currency) -> bool {
    match currency {
        Currency::Usd => true,
        Currency::Cny => false,
        _ => panic!("unrecognized contract variant"),
    }
}

impl Funds {
    fn is_open(&self, account: &AccountId, currency: Currency) -> bool {
        self.opened
            .borrow()
            .iter()
            .any(|(opened_account, opened_currency)| {
                opened_account == account && *opened_currency == currency
            })
    }

    fn recorded(
        &self,
        account: &AccountId,
        currency: Currency,
        credit: &CreditId,
    ) -> Option<Money> {
        self.posted.borrow().iter().find_map(|row| {
            if row.account == *account && row.currency == currency && row.credit == *credit {
                Some(row.amount)
            } else {
                None
            }
        })
    }

    fn balance(&self, account: &AccountId, currency: Currency) -> Option<u64> {
        self.posted.borrow().iter().try_fold(0_u64, |total, row| {
            if row.account == *account && row.currency == currency {
                total.checked_add(row.amount.minor_units)
            } else {
                Some(total)
            }
        })
    }
}

impl Funding for Funds {
    type Error = ();

    fn open_account(
        &self,
        account: &AccountId,
        currency: Currency,
    ) -> impl Future<Output = Result<Opened, FundingError<Self::Error>>> + Send {
        let result = if accepts_currency(currency) {
            if self.is_open(account, currency) {
                Ok(Opened::AlreadyOpen)
            } else {
                self.opened.borrow_mut().push((account.clone(), currency));
                Ok(Opened::Created)
            }
        } else {
            Err(FundingError::Rejected(
                FundingRejection::UnsupportedCurrency,
            ))
        };
        core::future::ready(result)
    }

    fn credit(
        &self,
        account: &AccountId,
        credit: &CreditId,
        amount: Money,
    ) -> impl Future<Output = Result<Credited, FundingError<Self::Error>>> + Send {
        let result = if credit.0.is_empty() {
            rejected(FundingRejection::EmptyCreditId)
        } else if amount.minor_units == 0 {
            rejected(FundingRejection::ZeroAmount)
        } else if !accepts_currency(amount.currency) {
            rejected(FundingRejection::UnsupportedCurrency)
        } else if !self.is_open(account, amount.currency) {
            rejected(FundingRejection::NotOpened)
        } else if let Some(previous) = self.recorded(account, amount.currency, credit) {
            if previous == amount {
                Ok(Credited::AlreadyApplied)
            } else {
                rejected(FundingRejection::ConflictingCredit)
            }
        } else if self
            .balance(account, amount.currency)
            .and_then(|total| total.checked_add(amount.minor_units))
            .is_none()
        {
            rejected(FundingRejection::Overflow)
        } else {
            self.posted.borrow_mut().push(Posted {
                account: account.clone(),
                currency: amount.currency,
                credit: credit.clone(),
                amount,
            });
            Ok(Credited::Applied)
        };
        core::future::ready(result)
    }
}

fn funding_code(reason: FundingRejection) -> u8 {
    match reason {
        FundingRejection::UnsupportedCurrency => 0,
        FundingRejection::EmptyCreditId => 1,
        FundingRejection::ZeroAmount => 2,
        FundingRejection::NotOpened => 3,
        FundingRejection::ConflictingCredit => 4,
        FundingRejection::Overflow => 5,
        _ => panic!("unrecognized contract variant"),
    }
}

fn usd(minor_units: u64) -> Money {
    Money::new(Currency::Usd, minor_units)
}

fn rejected(reason: FundingRejection) -> Result<Credited, FundingError<()>> {
    Err(FundingError::Rejected(reason))
}

#[test]
fn funding_open_and_credit_cover_the_rejections() {
    let funds = Funds {
        opened: RefCell::new(Vec::new()),
        posted: RefCell::new(Vec::new()),
    };
    let account = AccountId::new(String::from("a"));
    let credit = CreditId::new(String::from("c-1"));
    ready(
        funds.credit(&account, &credit, usd(1)),
        rejected(FundingRejection::NotOpened),
    );
    ready(
        funds.credit(&account, &CreditId::new(String::new()), usd(1)),
        rejected(FundingRejection::EmptyCreditId),
    );
    ready(
        funds.credit(&account, &credit, usd(0)),
        rejected(FundingRejection::ZeroAmount),
    );
    ready(
        funds.open_account(&account, Currency::Usd),
        Ok(Opened::Created),
    );
    ready(
        funds.open_account(&account, Currency::Usd),
        Ok(Opened::AlreadyOpen),
    );
    ready(
        funds.credit(&account, &credit, usd(100)),
        Ok(Credited::Applied),
    );
    ready(
        funds.credit(&account, &credit, usd(100)),
        Ok(Credited::AlreadyApplied),
    );
    assert_eq!(
        funds.recorded(&account, Currency::Usd, &credit),
        Some(usd(100))
    );
    ready(
        funds.credit(&account, &credit, usd(50)),
        rejected(FundingRejection::ConflictingCredit),
    );
    assert_eq!(
        funds.recorded(&account, Currency::Usd, &credit),
        Some(usd(100))
    );
    assert_eq!(funds.posted.borrow().len(), 1);
    assert_eq!(funding_code(FundingRejection::ZeroAmount), 2);
    assert_eq!(funding_code(FundingRejection::ConflictingCredit), 4);
}

#[test]
fn funding_rejects_unsupported_currency_and_overflow() {
    let funds = Funds {
        opened: RefCell::new(Vec::new()),
        posted: RefCell::new(Vec::new()),
    };
    let account = AccountId::new(String::from("a"));
    let other = AccountId::new(String::from("b"));
    let credit = CreditId::new(String::from("c-max"));
    let cny = Money::new(Currency::Cny, 1);
    ready(
        funds.open_account(&account, Currency::Cny),
        Err(FundingError::Rejected(
            FundingRejection::UnsupportedCurrency,
        )),
    );
    ready(
        funds.credit(&account, &credit, cny),
        rejected(FundingRejection::UnsupportedCurrency),
    );
    assert!(funds.opened.borrow().is_empty());
    assert!(funds.posted.borrow().is_empty());
    ready(
        funds.open_account(&account, Currency::Usd),
        Ok(Opened::Created),
    );
    ready(
        funds.open_account(&other, Currency::Usd),
        Ok(Opened::Created),
    );
    ready(
        funds.credit(&account, &credit, usd(u64::MAX)),
        Ok(Credited::Applied),
    );
    ready(
        funds.credit(&account, &credit, usd(u64::MAX)),
        Ok(Credited::AlreadyApplied),
    );
    ready(
        funds.credit(&account, &CreditId::new(String::from("c-more")), usd(1)),
        rejected(FundingRejection::Overflow),
    );
    assert_eq!(
        funds.recorded(&account, Currency::Usd, &credit),
        Some(usd(u64::MAX))
    );
    assert_eq!(funds.recorded(&account, Currency::Cny, &credit), None);
    assert_eq!(funds.posted.borrow().len(), 1);
    ready(
        funds.credit(&other, &credit, usd(u64::MAX)),
        Ok(Credited::Applied),
    );
    assert_eq!(
        funds.recorded(&other, Currency::Usd, &credit),
        Some(usd(u64::MAX))
    );
    assert_eq!(funds.posted.borrow().len(), 2);
}

fn sample_pending() -> PendingHold {
    PendingHold::new(
        HoldId::new(String::from("owned")),
        AccountId::new(String::from("a")),
        RequestId::new(String::from("r")),
        KeyId::new(String::from("k")),
        usd(10),
        UnixMillis::new(100),
    )
}

#[test]
fn open_hold_id_is_passed_to_settle_and_release() {
    let wallet = Stub;
    ready(
        wallet.open_holds_created_before(UnixMillis::new(100)),
        Ok(Vec::new()),
    );
    let listed = take_ready(wallet.open_holds_created_before(UnixMillis::new(200)));
    assert!(matches!(
        listed,
        Some(Ok(ref holds)) if holds.len() == 1
    ));
    if let Some(Ok(holds)) = listed {
        let pending = &holds[0];
        assert_eq!(pending, &sample_pending());
        drive(wallet.settle(
            &pending.account,
            &pending.request,
            &pending.hold,
            pending.amount,
            &basis("ch-a", 1),
        ));
        drive(wallet.release(&pending.account, &pending.request, &pending.hold));
        assert_ne!(pending.hold, HoldId::new(String::from("other")));
    }
}

#[test]
fn credit_and_request_references_never_collide() {
    let request = EntryRef::Request(RequestId::new(String::from("x")));
    let credit = EntryRef::Credit(CreditId::new(String::from("x")));
    assert_eq!(reference_code(&request), 0);
    assert_eq!(reference_code(&credit), 1);
    assert_ne!(request, credit);
}

fn missing<T>() -> Result<T, PriceVersionError<()>> {
    Err(PriceVersionError::Rejected(
        PriceVersionRejection::NoEffectiveVersion,
    ))
}

fn duplicate<T>() -> Result<T, PriceVersionError<()>> {
    Err(PriceVersionError::Rejected(
        PriceVersionRejection::DuplicateEffectiveAt,
    ))
}

fn price_code(reason: PriceVersionRejection) -> u8 {
    match reason {
        PriceVersionRejection::NoEffectiveVersion => 0,
        PriceVersionRejection::DuplicateEffectiveAt => 1,
        _ => panic!("unrecognized contract variant"),
    }
}

fn token_prices(input: u64, cached: u64, output: u64) -> TokenPrices {
    TokenPrices::new(usd(input), usd(cached), usd(output))
}

fn official(id: &str, at: u64, amount: u64) -> OfficialPriceVersion {
    OfficialPriceVersion::new(
        OfficialPriceVersionId::new(String::from(id)),
        PlatformId::new(String::from("openai")),
        ModelId::new(String::from("gpt-4o-mini")),
        token_prices(amount, amount, amount),
        UnixMillis::new(at),
        VersionOrigin::new(String::from("page")),
    )
}

fn insert_row<T, F>(rows: &RefCell<Vec<T>>, row: T, clashes: F) -> Result<(), PriceVersionError<()>>
where
    F: Fn(&T, &T) -> bool,
{
    let mut stored = rows.borrow_mut();
    if stored.iter().any(|existing| clashes(existing, &row)) {
        duplicate()
    } else {
        stored.push(row);
        Ok(())
    }
}

fn latest<T, M, E>(
    rows: &RefCell<Vec<T>>,
    at: UnixMillis,
    matches: M,
    effective_at: E,
) -> Result<T, PriceVersionError<()>>
where
    T: Clone,
    M: Fn(&T) -> bool,
    E: Fn(&T) -> UnixMillis,
{
    let stored = rows.borrow();
    stored
        .iter()
        .filter(|row| matches(row) && effective_at(row) <= at)
        .max_by_key(|row| effective_at(row))
        .cloned()
        .ok_or(PriceVersionError::Rejected(
            PriceVersionRejection::NoEffectiveVersion,
        ))
}

#[derive(Default)]
struct Versions {
    official: RefCell<Vec<OfficialPriceVersion>>,
    discount: RefCell<Vec<DiscountVersion>>,
    selling: RefCell<Vec<SellingPriceVersion>>,
}

macro_rules! version_pair {
    (
        $insert:ident,
        $query:ident,
        $ty:ty,
        $field:ident,
        $a:ident: $ta:ty,
        $b:ident: $tb:ty,
        $fa:ident,
        $fb:ident
    ) => {
        fn $insert(
            &self,
            version: $ty,
        ) -> impl Future<Output = Result<(), PriceVersionError<Self::Error>>> + Send {
            core::future::ready(insert_row(&self.$field, version, |left, right| {
                left.$fa == right.$fa
                    && left.$fb == right.$fb
                    && left.effective_at == right.effective_at
            }))
        }

        fn $query(
            &self,
            $a: &$ta,
            $b: &$tb,
            at: UnixMillis,
        ) -> impl Future<Output = Result<$ty, PriceVersionError<Self::Error>>> + Send {
            core::future::ready(latest(
                &self.$field,
                at,
                |row| row.$fa == *$a && row.$fb == *$b,
                |row| row.effective_at,
            ))
        }
    };
}

impl PriceVersions for Versions {
    type Error = ();

    version_pair!(insert_official, official_at, OfficialPriceVersion, official, platform: PlatformId, model: ModelId, platform, model);
    version_pair!(insert_discount, discount_at, DiscountVersion, discount, channel: ChannelId, scope: DiscountScope, channel, scope);
    version_pair!(insert_selling, selling_at, SellingPriceVersion, selling, channel: ChannelId, model: ModelId, channel, model);
}

fn playback<T, Fut, Q>(query: &Q, steps: &[(u64, Result<T, PriceVersionError<()>>)])
where
    T: Clone + PartialEq + core::fmt::Debug,
    Fut: Future<Output = Result<T, PriceVersionError<()>>> + Send,
    Q: Fn(UnixMillis) -> Fut,
{
    for step in steps {
        ready(query(UnixMillis::new(step.0)), step.1.clone());
    }
}

fn assert_versions<T, Ins, InFut, Q, QFut>(insert: &Ins, query: &Q, early: T, later: T, clash: T)
where
    T: Clone + PartialEq + core::fmt::Debug,
    Ins: Fn(T) -> InFut,
    InFut: Future<Output = Result<(), PriceVersionError<()>>> + Send,
    Q: Fn(UnixMillis) -> QFut,
    QFut: Future<Output = Result<T, PriceVersionError<()>>> + Send,
{
    ready(insert(early.clone()), Ok(()));
    playback(
        query,
        &[
            (99, missing()),
            (100, Ok(early.clone())),
            (150, Ok(early.clone())),
        ],
    );
    ready(insert(later.clone()), Ok(()));
    playback(
        query,
        &[
            (150, Ok(early)),
            (200, Ok(later.clone())),
            (250, Ok(later.clone())),
        ],
    );
    ready(insert(clash), duplicate());
    playback(query, &[(250, Ok(later))]);
}

#[test]
fn price_versions_follow_effective_time() {
    let store = Versions::default();
    let early = official("o1", 100, 10);
    let later = official("o2", 200, 20);
    let mut clash = later.clone();
    clash.id = OfficialPriceVersionId::new(String::from("o3"));
    clash.prices = token_prices(3, 3, 3);
    let platform = early.platform.clone();
    let model = early.model.clone();
    assert_versions(
        &|version| store.insert_official(version),
        &|at| store.official_at(&platform, &model, at),
        early,
        later,
        clash,
    );
    ready(
        store.official_at(
            &PlatformId::new(String::from("OpenAI")),
            &model,
            UnixMillis::new(250),
        ),
        missing(),
    );
    assert_eq!(price_code(PriceVersionRejection::NoEffectiveVersion), 0);
    assert_eq!(price_code(PriceVersionRejection::DuplicateEffectiveAt), 1);
    assert!(matches!(
        PriceVersionError::<()>::Storage(()),
        PriceVersionError::Storage(())
    ));
}

fn discount(id: &str, scope: DiscountScope, at: u64, numerator: u64) -> DiscountVersion {
    DiscountVersion::new(
        DiscountVersionId::new(String::from(id)),
        ChannelId::new(String::from("qiniu")),
        scope,
        DiscountRatio::new(numerator, 10),
        UnixMillis::new(at),
        VersionOrigin::new(String::from("page")),
    )
}

fn selling(id: &str, at: u64, cost_input: u64, selling_input: u64) -> SellingPriceVersion {
    SellingPriceVersion::new(
        (
            SellingPriceVersionId::new(String::from(id)),
            ChannelId::new(String::from("qiniu")),
            ModelId::new(String::from("gpt-4o-mini")),
        ),
        (
            token_prices(cost_input, 20, 40),
            token_prices(selling_input, 21, 42),
        ),
        UnixMillis::new(at),
        (
            OfficialPriceVersionId::new(String::from("o1")),
            DiscountVersionId::new(String::from("d1")),
        ),
    )
}

#[test]
fn discount_and_selling_versions_follow_effective_time() {
    let store = Versions::default();
    let scope = DiscountScope::Model(ModelId::new(String::from("gpt-4o-mini")));
    let whole = discount("whole", DiscountScope::Channel, 50, 8);
    let channel = whole.channel.clone();
    ready(store.insert_discount(whole.clone()), Ok(()));
    ready(
        store.discount_at(&channel, &DiscountScope::Channel, UnixMillis::new(50)),
        Ok(whole.clone()),
    );
    ready(
        store.discount_at(&channel, &scope, UnixMillis::new(80)),
        missing(),
    );
    let early = discount("d1", scope.clone(), 100, 9);
    let later = discount("d2", scope.clone(), 200, 6);
    let mut clash = later.clone();
    clash.id = DiscountVersionId::new(String::from("d3"));
    clash.ratio.numerator = 5;
    assert_versions(
        &|version| store.insert_discount(version),
        &|at| store.discount_at(&channel, &scope, at),
        early,
        later,
        clash,
    );
    ready(
        store.discount_at(&channel, &DiscountScope::Channel, UnixMillis::new(250)),
        Ok(whole),
    );
    ready(
        store.discount_at(
            &ChannelId::new(String::from("Qiniu")),
            &scope,
            UnixMillis::new(250),
        ),
        missing(),
    );

    let selling_early = selling("s1", 100, 30, 31);
    let selling_later = selling("s2", 200, 40, 42);
    let mut selling_clash = selling_later.clone();
    selling_clash.id = SellingPriceVersionId::new(String::from("s3"));
    selling_clash.selling = token_prices(1, 2, 3);
    let selling_channel = selling_early.channel.clone();
    let selling_model = selling_early.model.clone();
    assert_versions(
        &|version| store.insert_selling(version),
        &|at| store.selling_at(&selling_channel, &selling_model, at),
        selling_early,
        selling_later,
        selling_clash,
    );
    ready(
        store.selling_at(
            &ChannelId::new(String::from("other")),
            &selling_model,
            UnixMillis::new(250),
        ),
        missing(),
    );
}

fn basis(channel: &str, at: u64) -> PricingBasis {
    PricingBasis::new(
        ChannelId::new(String::from(channel)),
        ModelId::new(String::from("gpt-4o-mini")),
        SellingPriceVersionId::new(String::from("sp-1")),
        token_prices(100, 20, 40),
        token_prices(105, 21, 42),
        CustomerType::Stable,
        UnixMillis::new(at),
    )
}

#[test]
fn settle_basis_names_the_actual_channel_and_the_arrival_time() {
    let served = basis("ch-b", 5);
    let tried = basis("ch-a", 5);
    assert_ne!(served, tried);
    assert_eq!(served.at, tried.at);
    assert_eq!(served.price, tried.price);
    let revenue = Entry::new(
        EntryRef::Request(RequestId::new(String::from("r"))),
        LedgerAccount::Revenue,
        Some(KeyId::new(String::from("k"))),
        Direction::Credit,
        usd(10),
        UnixMillis::new(9),
        Some(served.clone()),
    );
    let funding = {
        let mut updated = revenue.clone();
        updated.basis = None;
        updated
    };
    assert_ne!(revenue, funding);
    assert_eq!(
        revenue.basis.as_ref().map(|b| &b.channel),
        Some(&served.channel)
    );
    drive(Ledger::record(&Stub, &[revenue, funding]));
}

#[test]
fn selling_price_is_cost_plus_five_percent() {
    let cost = token_prices(100, 20, 40);
    let marked = token_prices(105, 21, 42);
    assert_eq!(marked.input.minor_units, cost.input.minor_units * 21 / 20);
    assert_eq!(
        marked.cached_input.minor_units,
        cost.cached_input.minor_units * 21 / 20
    );
    assert_eq!(marked.output.minor_units, cost.output.minor_units * 21 / 20);
    let version = selling("s", 1, 100, 105);
    assert_eq!(version.cost, token_prices(100, 20, 40));
    assert_eq!(version.selling, token_prices(105, 21, 42));
}
