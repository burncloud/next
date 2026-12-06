/// 钱包或账本业务拒绝的原因。
///
/// `OverdraftLimitExceeded`：实际结算金额超过冻结额且从可用余额补扣后将低于允许的小额负余额下限（USD 默认为 `-$5.00`，即 `-5_000_000_000` 纳单位）。冻结保持未结束并告警，待充值后补结。
/// `UnsupportedCurrency`：结算依据（`PricingBasis`）中的单价含不受支持的币种（非 `USD`，含全非 `USD` 或混用币种）。
/// `Overflow`：金额相加溢出，或结算依据（`PricingBasis`）的时刻 `at` 或任一单价超出可表示范围（超过 `i64::MAX`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BillingRejection {
    InsufficientBalance,
    DuplicateRequest,
    LimitExceeded,
    CurrencyMismatch,
    HoldNotFound,
    OverdraftLimitExceeded,
    AlreadySettled,
    AlreadyReleased,
    Unbalanced,
    Overflow,
    HoldMismatch,
    UnsupportedCurrency,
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
