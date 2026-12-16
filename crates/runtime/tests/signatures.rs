use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};
use core::time::Duration;

use std::collections::BTreeMap;
use std::sync::Mutex;

use billing::errors::{BillingRejection, WalletError};
use billing::model::{
    DiscountVersionId, HoldId, KeyCap, ModelUsage, OfficialPriceVersionId, PendingHold,
    PricingBasis, SellingPriceVersion, SellingPriceVersionId, TokenPrices, TokenUsage,
    DEFAULT_USD_OVERDRAFT_LIMIT,
};
use billing::ports::{Pricing, Quoted, Wallet};
use kernel::model::{
    AccountId, ChannelId, Currency, CustomerType, KeyId, ModelId, Money, RequestId, SignedMoney,
    UnixMillis,
};
use router::ports::ByteStream;
use runtime::errors::{ReconcileError, Rejection};
use runtime::events::{
    ActualCost, ChannelFailed, ChannelFailure, Fault, HoldExpiredReleased, MeterFailed,
    SettlementCapped, Shortfall, Stage, UsageUnreadable, UsageUnreadableRatio,
};
use runtime::model::{ReconcileQuote, Reply, Suspended};
use runtime::ports::{Gateway, PriceSource, Reconciliation, Report, RequestIds, Spawn};

fn poll_once<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Rejected(Rejection),
}

impl From<Rejection> for Failure {
    fn from(rejection: Rejection) -> Self {
        Self::Rejected(rejection)
    }
}

struct Once(Option<Vec<u8>>);

impl ByteStream for Once {
    type Error = ();

    fn next_chunk(&mut self) -> impl Future<Output = Option<Result<Vec<u8>, Self::Error>>> + Send {
        core::future::ready(self.0.take().map(Ok))
    }
}

struct Stub;

impl Gateway for Stub {
    type Error = Failure;
    type Body = Once;

    fn handle(
        &self,
        key: &str,
        idempotency_key: Option<&str>,
        body: &[u8],
    ) -> impl Future<Output = Result<Reply<Self::Body>, Self::Error>> + Send {
        let reply = match (key, idempotency_key) {
            ("", _) => Err(Rejection::Unauthenticated.into()),
            (_, Some(_)) => Err(Rejection::DuplicateRequest.into()),
            _ => Ok(Reply {
                status: 200,
                streaming: true,
                body: Once(Some(body.to_vec())),
            }),
        };
        core::future::ready(reply)
    }
}

#[test]
fn gateway_is_async_and_streams() {
    let gateway = Stub;
    assert!(matches!(
        poll_once(gateway.handle("", None, b"x")),
        Some(Err(Failure::Rejected(Rejection::Unauthenticated)))
    ));
    assert!(matches!(
        poll_once(gateway.handle("k", Some("i"), b"x")),
        Some(Err(Failure::Rejected(Rejection::DuplicateRequest)))
    ));
    let reply = poll_once(gateway.handle("k", None, b"x"));
    assert!(matches!(
        &reply,
        Some(Ok(Reply {
            status: 200,
            streaming: true,
            ..
        }))
    ));
    if let Some(Ok(mut reply)) = reply {
        assert_eq!(
            poll_once(reply.body.next_chunk()),
            Some(Some(Ok(b"x".to_vec())))
        );
        assert_eq!(poll_once(reply.body.next_chunk()), Some(None));
    }
}

#[test]
fn events_carry_account_and_actual_cost() {
    let held = Money {
        currency: Currency::Usd,
        minor_units: 10,
    };
    let unreadable = UsageUnreadable {
        request: RequestId(String::from("r")),
        account: AccountId(String::from("a")),
        key: KeyId(String::from("k")),
        held,
        at: UnixMillis(1),
    };
    let capped = SettlementCapped {
        request: unreadable.request.clone(),
        account: unreadable.account.clone(),
        key: unreadable.key.clone(),
        held,
        actual: ActualCost::Overflow,
        at: UnixMillis(2),
    };
    assert_eq!(capped.account, unreadable.account);
    assert_ne!(
        capped.actual,
        ActualCost::Priced(Money {
            currency: Currency::Usd,
            minor_units: 11,
        })
    );
    let ratio = UsageUnreadableRatio {
        decided: 100,
        unreadable: 1,
        window: 100,
        ratio_num: 1,
        ratio_den: 100,
        at: UnixMillis(3),
    };
    let failed = MeterFailed {
        request: unreadable.request.clone(),
        account: unreadable.account.clone(),
        key: unreadable.key.clone(),
        held,
        at: UnixMillis(4),
    };
    let fault = Fault {
        stage: Stage::Prices,
        request: None,
        account: Some(unreadable.account.clone()),
        attempts: 1,
        detail: String::new(),
    };
    let expired = HoldExpiredReleased {
        hold: HoldId(String::from("h-exp")),
        request: unreadable.request.clone(),
        account: unreadable.account.clone(),
        key: unreadable.key.clone(),
        held,
        created_at: UnixMillis(1),
        released_at: UnixMillis(86_400_002),
    };
    let report = Reporter;
    report.usage_unreadable(&unreadable);
    report.usage_unreadable_ratio(&ratio);
    report.settlement_capped(&capped, Shortfall::Overflow);
    report.meter_failed(&failed);
    report.hold_expired_released(&expired);
    report.fault(&fault);
    assert!(matches!(Shortfall::Minor(2), Shortfall::Minor(2)));
    assert!(matches!(
        Shortfall::CurrencyMismatch,
        Shortfall::CurrencyMismatch
    ));
}

struct Prices(SellingPriceVersion);

impl Quoted for Prices {
    fn version(&self) -> &SellingPriceVersion {
        &self.0
    }
}

impl Pricing for Prices {
    type Usage = ModelUsage;
    type Error = ();

    fn price(&self, usage: &Self::Usage) -> Result<Money, Self::Error> {
        let tokens = &usage.tokens;
        let Some(units) = tokens
            .input_tokens
            .checked_add(tokens.cached_input_tokens)
            .and_then(|sum| sum.checked_add(tokens.output_tokens))
            .filter(|units| *units > 0 && !usage.model.0.is_empty())
        else {
            return Err(());
        };
        Ok(Money {
            currency: Currency::Usd,
            minor_units: units,
        })
    }
}

fn sold(channel: &ChannelId, model: &ModelId, at: UnixMillis) -> SellingPriceVersion {
    SellingPriceVersion {
        id: SellingPriceVersionId(String::from("sp-1")),
        channel: channel.clone(),
        model: model.clone(),
        cost: prices(100, 20, 40),
        selling: prices(105, 21, 42),
        effective_at: at,
        official: OfficialPriceVersionId(String::from("op-1")),
        discount: DiscountVersionId(String::from("dv-1")),
    }
}

struct Source(bool);

impl PriceSource for Source {
    type Prices = Prices;
    type Error = ();

    fn snapshot(
        &self,
        channel: &ChannelId,
        model: &ModelId,
        at: UnixMillis,
    ) -> impl Future<Output = Result<Self::Prices, Self::Error>> + Send {
        core::future::ready(if self.0 {
            Err(())
        } else {
            Ok(Prices(sold(channel, model, at)))
        })
    }
}

struct Ids(Mutex<u64>);

impl RequestIds for Ids {
    fn next_id(&self) -> RequestId {
        let mut guard = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = *guard;
        *guard = id.saturating_add(1);
        RequestId(id.to_string())
    }
}

struct Spawner;

impl Spawn for Spawner {
    fn spawn<F>(&self, task: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        assert_eq!(poll_once(task), Some(()));
    }

    fn sleep(&self, _duration: Duration) -> impl Future<Output = ()> + Send {
        core::future::ready(())
    }
}

struct Reporter;

impl Report for Reporter {
    fn usage_unreadable(&self, event: &UsageUnreadable) {
        assert_eq!(event.held.minor_units, 10);
    }

    fn usage_unreadable_ratio(&self, event: &UsageUnreadableRatio) {
        assert_eq!((event.ratio_num, event.ratio_den), (1, 100));
    }

    fn settlement_capped(&self, event: &SettlementCapped, shortfall: Shortfall) {
        assert_eq!(
            (event.held.minor_units, shortfall),
            (10, Shortfall::Overflow)
        );
    }

    fn meter_failed(&self, event: &MeterFailed) {
        assert_eq!(event.held.currency, Currency::Usd);
    }

    fn channel_failed(&self, event: &ChannelFailed) {
        assert_eq!(
            (event.channel.0.as_str(), event.failure),
            ("ch-a", ChannelFailure::RateLimited)
        );
    }

    fn hold_expired_released(&self, event: &HoldExpiredReleased) {
        assert_eq!(
            (event.hold.0.as_str(), event.held.minor_units),
            ("h-exp", 10)
        );
    }

    fn fault(&self, fault: &Fault) {
        assert_eq!((fault.stage, fault.detail.as_str()), (Stage::Prices, ""));
    }
}

fn usage(model: &str, input_tokens: u64) -> ModelUsage {
    ModelUsage {
        model: ModelId(String::from(model)),
        tokens: TokenUsage {
            input_tokens,
            cached_input_tokens: 0,
            output_tokens: 0,
        },
    }
}

#[test]
fn missing_or_zero_price_is_rejected() {
    let channel = ChannelId(String::from("ch-a"));
    let model = ModelId(String::from("m"));
    let at = UnixMillis(7);
    assert!(matches!(
        poll_once(Source(true).snapshot(&channel, &model, at)),
        Some(Err(()))
    ));
    assert!(matches!(
        poll_once(Source(false).snapshot(&channel, &model, at)),
        Some(Ok(Prices(_)))
    ));
    let prices = Prices(sold(&channel, &model, at));
    assert!(prices.price(&usage("", 3)).is_err());
    assert!(prices.price(&usage("m", 0)).is_err());
    assert_eq!(
        prices.price(&usage("m", 3)),
        Ok(Money {
            currency: Currency::Usd,
            minor_units: 3,
        })
    );
}

#[test]
fn request_ids_do_not_repeat_and_spawn_finishes() {
    let ids = Ids(Mutex::new(1));
    assert_ne!(ids.next_id(), ids.next_id());
    Spawner.spawn(core::future::ready(()));
    assert_eq!(poll_once(Spawner.sleep(Duration::from_millis(1))), Some(()));
}

fn usd(minor_units: u64) -> Money {
    Money {
        currency: Currency::Usd,
        minor_units,
    }
}

fn hold(id: &str, account: &str, request: &str, at: u64, minor: u64) -> PendingHold {
    PendingHold {
        hold: HoldId(String::from(id)),
        account: AccountId(String::from(account)),
        request: RequestId(String::from(request)),
        key: KeyId(String::from("k")),
        amount: usd(minor),
        created_at: UnixMillis(at),
    }
}

fn pending_of(item: &Suspended) -> &PendingHold {
    match item {
        Suspended::UsageUnreadable { pending, .. }
        | Suspended::ReleaseUnfinished(pending)
        | Suspended::SettleUnfinished { pending, .. } => pending,
    }
}

fn basis_of(item: &Suspended) -> Option<&PricingBasis> {
    match item {
        Suspended::UsageUnreadable { basis, .. } | Suspended::SettleUnfinished { basis, .. } => {
            Some(basis)
        }
        Suspended::ReleaseUnfinished(_) => None,
    }
}

fn prices(input: u64, cached: u64, output: u64) -> TokenPrices {
    TokenPrices {
        input: usd(input),
        cached_input: usd(cached),
        output: usd(output),
    }
}

fn basis(channel: &str) -> PricingBasis {
    PricingBasis {
        channel: ChannelId(String::from(channel)),
        model: ModelId(String::from("m")),
        price: SellingPriceVersionId(String::from("sp-1")),
        cost: prices(100, 20, 40),
        selling: prices(105, 21, 42),
        customer: CustomerType::Stable,
        at: UnixMillis(5),
    }
}

fn wallet_reject(rejection: BillingRejection) -> ReconcileError<()> {
    ReconcileError::Wallet(WalletError::Rejected(rejection))
}

fn locate(rows: &[Suspended], pending: &PendingHold) -> Result<usize, ReconcileError<()>> {
    let Some(index) = rows.iter().position(|item| {
        let row = pending_of(item);
        row.account == pending.account && row.request == pending.request
    }) else {
        return Err(ReconcileError::NotSuspended);
    };
    if pending_of(&rows[index]).hold == pending.hold {
        Ok(index)
    } else {
        Err(wallet_reject(BillingRejection::HoldMismatch))
    }
}

fn validate_quote_and_basis(
    held: Money,
    priced: Money,
    basis: &PricingBasis,
    allow_zero: bool,
) -> Result<(), ReconcileError<()>> {
    if priced.currency != Currency::Usd || held.currency != Currency::Usd {
        return Err(wallet_reject(BillingRejection::CurrencyMismatch));
    }
    if priced.minor_units == 0 && !allow_zero {
        return Err(ReconcileError::ZeroPrice);
    }
    let rates = [
        basis.cost.input,
        basis.cost.cached_input,
        basis.cost.output,
        basis.selling.input,
        basis.selling.cached_input,
        basis.selling.output,
    ];
    if rates.iter().any(|rate| rate.currency != Currency::Usd) {
        return Err(wallet_reject(BillingRejection::UnsupportedCurrency));
    }
    if i64::try_from(priced.minor_units).is_err()
        || i64::try_from(basis.at.0).is_err()
        || rates
            .iter()
            .any(|rate| i64::try_from(rate.minor_units).is_err())
    {
        return Err(wallet_reject(BillingRejection::Overflow));
    }
    Ok(())
}

fn priced_ok(
    balance: i64,
    held: Money,
    priced: Money,
    allow_zero: bool,
) -> Result<i64, ReconcileError<()>> {
    if priced.currency != Currency::Usd || held.currency != Currency::Usd {
        return Err(wallet_reject(BillingRejection::CurrencyMismatch));
    }
    if priced.minor_units == 0 && !allow_zero {
        return Err(ReconcileError::ZeroPrice);
    }
    let floor = -i128::from(DEFAULT_USD_OVERDRAFT_LIMIT);
    if i64::try_from(priced.minor_units).is_err() {
        return Err(wallet_reject(BillingRejection::Overflow));
    }
    if priced.minor_units > held.minor_units {
        let extra = i128::from(priced.minor_units - held.minor_units);
        let next = i128::from(balance) - extra;
        if next < floor {
            return Err(wallet_reject(BillingRejection::OverdraftLimitExceeded));
        }
        i64::try_from(next).map_err(|_| wallet_reject(BillingRejection::Overflow))
    } else {
        let refund = i128::from(held.minor_units - priced.minor_units);
        let next = i128::from(balance) + refund;
        i64::try_from(next).map_err(|_| wallet_reject(BillingRejection::Overflow))
    }
}

struct BookState {
    rows: Vec<Suspended>,
    balances: BTreeMap<String, i64>,
    fail_wallet_once: bool,
}

fn apply_settle(
    state: &mut BookState,
    pending: &PendingHold,
    quote: ReconcileQuote,
) -> Result<(), ReconcileError<()>> {
    let index = locate(&state.rows, pending)?;
    let row = pending_of(&state.rows[index]);
    let held = row.amount;
    let account = row.account.0.clone();
    let balance = state.balances.get(&account).copied().unwrap_or(0);
    let (priced, allow_zero) = match &state.rows[index] {
        Suspended::ReleaseUnfinished(_) => return Err(ReconcileError::WrongAction),
        Suspended::SettleUnfinished { amount, basis, .. } => match quote {
            ReconcileQuote::Missing => return Err(ReconcileError::MissingPrice),
            ReconcileQuote::Zero => return Err(ReconcileError::ZeroPrice),
            ReconcileQuote::Priced(priced) if priced == *amount => {
                validate_quote_and_basis(held, priced, basis, true)?;
                (priced, true)
            }
            ReconcileQuote::Priced(_) => return Err(ReconcileError::AmountChanged),
        },
        Suspended::UsageUnreadable { pending, basis } => match quote {
            ReconcileQuote::Missing => return Err(ReconcileError::MissingPrice),
            ReconcileQuote::Zero => return Err(ReconcileError::ZeroPrice),
            ReconcileQuote::Priced(priced) => {
                validate_quote_and_basis(held, priced, basis, false)?;
                state.rows[index] = Suspended::SettleUnfinished {
                    pending: pending.clone(),
                    amount: priced,
                    basis: basis.clone(),
                };
                (priced, false)
            }
        },
    };
    if state.fail_wallet_once {
        state.fail_wallet_once = false;
        return Err(ReconcileError::Wallet(WalletError::Storage(())));
    }
    let outcome = priced_ok(balance, held, priced, allow_zero)?;
    state.balances.insert(account, outcome);
    state.rows.remove(index);
    Ok(())
}

fn apply_release(state: &mut BookState, pending: &PendingHold) -> Result<(), ReconcileError<()>> {
    let index = locate(&state.rows, pending)?;
    let row = pending_of(&state.rows[index]);
    let account = row.account.0.clone();
    let refund = i64::try_from(row.amount.minor_units)
        .map_err(|_| wallet_reject(BillingRejection::Overflow))?;
    match &state.rows[index] {
        Suspended::SettleUnfinished { .. } => Err(ReconcileError::WrongAction),
        Suspended::UsageUnreadable { .. } | Suspended::ReleaseUnfinished(_) => {
            let balance = state.balances.get(&account).copied().unwrap_or(0);
            let next = balance
                .checked_add(refund)
                .ok_or_else(|| wallet_reject(BillingRejection::Overflow))?;
            state.balances.insert(account, next);
            state.rows.remove(index);
            Ok(())
        }
    }
}

fn sorted(rows: &[Suspended]) -> Vec<Suspended> {
    let mut rows = rows.to_vec();
    rows.sort_by(|left, right| {
        let left = pending_of(left);
        let right = pending_of(right);
        left.created_at
            .cmp(&right.created_at)
            .then_with(|| left.account.0.cmp(&right.account.0))
            .then_with(|| left.request.0.cmp(&right.request.0))
    });
    rows
}

struct Books(Mutex<BookState>);

impl Books {
    fn credit(&self, account: &str, amount: i64) {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = state.balances.entry(String::from(account)).or_insert(0);
        *entry += amount;
    }

    fn balance_of(&self, account: &str) -> i64 {
        let state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.balances.get(account).copied().unwrap_or(0)
    }

    fn fail_next_wallet_settle(&self) {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.fail_wallet_once = true;
    }
}

impl Reconciliation for Books {
    type Error = ();

    fn suspended(&self) -> impl Future<Output = Result<Vec<Suspended>, ReconcileError<()>>> + Send {
        let state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        core::future::ready(Ok(sorted(&state.rows)))
    }

    fn settle(
        &self,
        pending: &PendingHold,
        quote: ReconcileQuote,
    ) -> impl Future<Output = Result<(), ReconcileError<()>>> + Send {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        core::future::ready(apply_settle(&mut state, pending, quote))
    }

    fn release(
        &self,
        pending: &PendingHold,
    ) -> impl Future<Output = Result<(), ReconcileError<()>>> + Send {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        core::future::ready(apply_release(&mut state, pending))
    }
}

fn sample_books() -> Books {
    Books(Mutex::new(BookState {
        rows: vec![
            Suspended::SettleUnfinished {
                pending: hold("s", "b", "rs", 20, 40),
                amount: usd(15),
                basis: basis("ch-b"),
            },
            Suspended::UsageUnreadable {
                pending: hold("u", "a", "ru", 10, 50),
                basis: basis("ch-a"),
            },
            Suspended::UsageUnreadable {
                pending: hold("v", "a", "rv", 11, 30),
                basis: basis("ch-a"),
            },
            Suspended::ReleaseUnfinished(hold("r", "a", "rr", 15, 7)),
        ],
        balances: BTreeMap::new(),
        fail_wallet_once: false,
    }))
}

fn requests_of(rows: &[Suspended]) -> Vec<&str> {
    rows.iter()
        .map(|item| pending_of(item).request.0.as_str())
        .collect()
}

fn rows_of(books: &Books) -> Vec<Suspended> {
    match poll_once(books.suspended()) {
        Some(Ok(rows)) => rows,
        Some(Err(_)) | None => Vec::new(),
    }
}

fn settle_is(
    books: &Books,
    pending: &PendingHold,
    quote: ReconcileQuote,
    expected: Result<(), ReconcileError<()>>,
) {
    assert_eq!(poll_once(books.settle(pending, quote)), Some(expected));
}

fn release_is(books: &Books, pending: &PendingHold, expected: Result<(), ReconcileError<()>>) {
    assert_eq!(poll_once(books.release(pending)), Some(expected));
}

const OPEN: [&str; 4] = ["ru", "rv", "rr", "rs"];

#[test]
fn reconciliation_keeps_the_hold_id() {
    let books = sample_books();
    let rows = rows_of(&books);
    assert_eq!(requests_of(&rows), OPEN);
    assert_eq!(rows_of(&books), rows);
    let unreadable = pending_of(&rows[0]).clone();
    let priced = pending_of(&rows[1]).clone();
    let release = pending_of(&rows[2]).clone();
    let settle = pending_of(&rows[3]).clone();
    let mut forged = unreadable.clone();
    forged.hold = HoldId(String::from("other"));
    let unknown = hold("x", "z", "rx", 1, 3);
    let mismatch = wallet_reject(BillingRejection::HoldMismatch);
    settle_is(
        &books,
        &unknown,
        ReconcileQuote::Priced(usd(1)),
        Err(ReconcileError::NotSuspended),
    );
    settle_is(
        &books,
        &forged,
        ReconcileQuote::Priced(usd(10)),
        Err(mismatch.clone()),
    );
    release_is(&books, &forged, Err(mismatch));
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Missing,
        Err(ReconcileError::MissingPrice),
    );
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Zero,
        Err(ReconcileError::ZeroPrice),
    );
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Priced(usd(0)),
        Err(ReconcileError::ZeroPrice),
    );
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Priced(Money {
            currency: Currency::Cny,
            minor_units: 10,
        }),
        Err(wallet_reject(BillingRejection::CurrencyMismatch)),
    );
    settle_is(
        &books,
        &settle,
        ReconcileQuote::Missing,
        Err(ReconcileError::MissingPrice),
    );
    settle_is(
        &books,
        &settle,
        ReconcileQuote::Zero,
        Err(ReconcileError::ZeroPrice),
    );
    release_is(&books, &settle, Err(ReconcileError::WrongAction));
    settle_is(
        &books,
        &settle,
        ReconcileQuote::Priced(usd(14)),
        Err(ReconcileError::AmountChanged),
    );
    settle_is(
        &books,
        &release,
        ReconcileQuote::Priced(usd(1)),
        Err(ReconcileError::WrongAction),
    );
    assert_eq!(requests_of(&rows_of(&books)), OPEN);
    settle_is(&books, &priced, ReconcileQuote::Priced(usd(10)), Ok(()));
    release_is(&books, &unreadable, Ok(()));
    settle_is(&books, &settle, ReconcileQuote::Priced(usd(15)), Ok(()));
    release_is(&books, &release, Ok(()));
    assert_eq!(rows_of(&books), Vec::new());
    release_is(&books, &unreadable, Err(ReconcileError::NotSuspended));
}

#[test]
fn reconciliation_overdraft_uses_current_balance_and_recovers_after_credit() {
    let books = sample_books();
    let rows = rows_of(&books);
    let unreadable = pending_of(&rows[0]).clone();
    let second = pending_of(&rows[1]).clone();
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Priced(usd(5_000_000_051)),
        Err(wallet_reject(BillingRejection::OverdraftLimitExceeded)),
    );
    release_is(&books, &unreadable, Err(ReconcileError::WrongAction));
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Priced(usd(5_000_000_050)),
        Err(ReconcileError::AmountChanged),
    );
    books.credit("a", 1);
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Priced(usd(5_000_000_051)),
        Ok(()),
    );
    assert_eq!(books.balance_of("a"), -5_000_000_000);
    settle_is(
        &books,
        &second,
        ReconcileQuote::Priced(usd(31)),
        Err(wallet_reject(BillingRejection::OverdraftLimitExceeded)),
    );
    books.credit("a", 1);
    settle_is(&books, &second, ReconcileQuote::Priced(usd(31)), Ok(()));
    assert_eq!(books.balance_of("a"), -5_000_000_000);
    assert_eq!(
        priced_ok(-2, usd(0), usd(u64::try_from(i64::MAX).unwrap_or(0)), false),
        Err(wallet_reject(BillingRejection::OverdraftLimitExceeded))
    );
    assert_eq!(
        priced_ok(
            i64::MAX,
            usd(0),
            usd(u64::try_from(i64::MAX).unwrap_or(0) + 1),
            false
        ),
        Err(wallet_reject(BillingRejection::Overflow))
    );
    assert_eq!(
        priced_ok(
            0,
            usd(50),
            usd(u64::try_from(i64::MAX).unwrap_or(0) + 1),
            false
        ),
        Err(wallet_reject(BillingRejection::Overflow))
    );
    assert_eq!(priced_ok(0, usd(10), usd(0), true), Ok(10));
}

#[test]
fn reconciliation_commits_settle_unfinished_before_wallet_storage_fault() {
    let books = sample_books();
    let rows = rows_of(&books);
    let unreadable = pending_of(&rows[0]).clone();
    books.fail_next_wallet_settle();
    settle_is(
        &books,
        &unreadable,
        ReconcileQuote::Priced(usd(25)),
        Err(ReconcileError::Wallet(WalletError::Storage(()))),
    );
    release_is(&books, &unreadable, Err(ReconcileError::WrongAction));
    settle_is(&books, &unreadable, ReconcileQuote::Priced(usd(25)), Ok(()));
}

#[test]
fn channel_failed_names_the_channel_and_why_it_was_skipped() {
    let event = ChannelFailed {
        request: RequestId(String::from("r")),
        channel: ChannelId(String::from("ch-a")),
        failure: ChannelFailure::RateLimited,
        at: UnixMillis(7),
    };
    Reporter.channel_failed(&event);
    assert_ne!(ChannelFailure::ConnectFailed, ChannelFailure::TimedOut);
}

#[test]
fn router_and_runtime_share_the_kernel_channel_failure_contract() {
    let detail = ChannelFailed {
        request: RequestId("r".into()),
        channel: ChannelId("ch-a".into()),
        failure: ChannelFailure::RateLimited,
        at: UnixMillis(7),
    };
    let report: fn(&Reporter, &ChannelFailed) = Reporter::channel_failed;
    report(&Reporter, &detail);
    let event = runtime::events::ChannelAttemptFailed {
        request: &detail.request,
        channel: &detail.channel,
        at: detail.at,
    };
    let common: kernel::events::ChannelAttemptFailed<'_> = event;
    let observed: router::events::ChannelAttemptFailed<'_> = common;
    assert_eq!(observed.request, &detail.request);
    assert_eq!(observed.channel, &detail.channel);
    assert_eq!(observed.at, detail.at);
    assert_eq!(detail.failure, ChannelFailure::RateLimited);
}

#[test]
fn suspended_holds_carry_the_basis_of_the_channel_that_served_them() {
    let rows = rows_of(&sample_books());
    let channels: Vec<Option<&str>> = rows
        .iter()
        .map(|item| basis_of(item).map(|found| found.channel.0.as_str()))
        .collect();
    assert_eq!(channels, [Some("ch-a"), Some("ch-a"), None, Some("ch-b")]);
}

fn basis_from<P: Quoted>(quoted: &P, customer: CustomerType, at: UnixMillis) -> PricingBasis {
    let version = quoted.version();
    PricingBasis {
        channel: version.channel.clone(),
        model: version.model.clone(),
        price: version.id.clone(),
        cost: version.cost,
        selling: version.selling,
        customer,
        at,
    }
}

struct Recorder(Mutex<Vec<(HoldId, Money, PricingBasis)>>);

impl Wallet for Recorder {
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
        hold: &HoldId,
        amount: Money,
        basis: &PricingBasis,
    ) -> impl Future<Output = Result<(), WalletError<Self::Error>>> + Send {
        if let Ok(mut settled) = self.0.lock() {
            settled.push((hold.clone(), amount, basis.clone()));
        }
        core::future::ready(Ok(()))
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
        _cutoff: UnixMillis,
    ) -> impl Future<Output = Result<Vec<PendingHold>, WalletError<Self::Error>>> + Send {
        core::future::pending()
    }
}

#[test]
fn snapshot_gives_the_basis_that_settle_receives() {
    let channel = ChannelId(String::from("ch-b"));
    let model = ModelId(String::from("m"));
    let at = UnixMillis(7);
    let Some(Ok(quote)) = poll_once(Source(false).snapshot(&channel, &model, at)) else {
        panic!("snapshot should be ready");
    };
    let basis = basis_from(&quote, CustomerType::Stable, at);
    assert_eq!(
        (&basis.channel, &basis.model, &basis.price),
        (
            &channel,
            &model,
            &SellingPriceVersionId(String::from("sp-1"))
        )
    );
    assert_eq!(
        (&basis.cost, &basis.selling),
        (&prices(100, 20, 40), &prices(105, 21, 42))
    );
    assert_eq!((basis.customer, basis.at), (CustomerType::Stable, at));

    let wallet = Recorder(Mutex::new(Vec::new()));
    let account = AccountId(String::from("a"));
    let request = RequestId(String::from("r"));
    let hold = HoldId(String::from("h"));
    let amount = usd(3);
    assert_eq!(
        poll_once(wallet.settle(&account, &request, &hold, amount, &basis)),
        Some(Ok(()))
    );
    let settled = wallet.0.lock().map(|rows| rows.clone()).ok();
    assert_eq!(settled, Some(vec![(hold, amount, basis)]));
}
