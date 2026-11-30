#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BillingRejection {
    InsufficientBalance,
    DuplicateRequest,
    LimitExceeded,
    CurrencyMismatch,
    HoldNotFound,
    SettlementExceedsHold,
    AlreadySettled,
    AlreadyReleased,
    Unbalanced,
    Overflow,
    HoldMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WalletError<E> {
    Rejected(BillingRejection),
    Storage(E),
}

/// 开户或入账被拒绝的原因。接受哪些币种不在这里规定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FundingRejection {
    UnsupportedCurrency,
    EmptyCreditId,
    ZeroAmount,
    NotOpened,
    ConflictingCredit,
    Overflow,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FundingError<E> {
    Rejected(FundingRejection),
    Storage(E),
}

/// 价格版本被拒绝的原因。
///
/// `NoEffectiveVersion`：该查询键在该时刻没有生效版本。
/// `DuplicateEffectiveAt`：同一查询键、同一生效时间已经有一条。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PriceVersionRejection {
    NoEffectiveVersion,
    DuplicateEffectiveAt,
}

/// 价格版本失败。`Rejected` 是业务拒绝，`Storage` 是存储失败，`E` 由实现定义。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PriceVersionError<E> {
    Rejected(PriceVersionRejection),
    Storage(E),
}
