/// 钱包或账本业务拒绝的原因。
///
/// `OverdraftLimitExceeded`：实际结算金额超过冻结额且从可用余额补扣后将低于允许的小额负余额下限（USD 默认为 `-$5.00`，即 `-5_000_000_000` 纳单位）。冻结保持未结束并告警，待充值后补结。
/// `UnsupportedCurrency`：结算依据（`PricingBasis`）中的单价含不受支持的币种（非 `USD`，含全非 `USD` 或混用币种）。
/// `Overflow`：金额相加溢出，或结算依据（`PricingBasis`）的时刻 `at` 或任一单价超出可表示范围（超过 `i64::MAX`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BillingRejection {
    /// 账户可用余额不足或已处于负余额状态。
    InsufficientBalance,
    /// 同一 `(account, request)` 已存在冻结或结算记录。
    DuplicateRequest,
    /// 消费金额加上在途冻结超过密钥限额。
    LimitExceeded,
    /// 涉及的余额、限额或金额币种不一致。
    CurrencyMismatch,
    /// 找不到目标 `(account, request)` 对应的冻结记录。
    HoldNotFound,
    /// 实际结算补扣后可用余额将低于允许的小额负余额下限。
    OverdraftLimitExceeded,
    /// 目标冻结已完成结算，不能重复结算或释放。
    AlreadySettled,
    /// 目标冻结已释放，不能再次释放或结算。
    AlreadyReleased,
    /// 复式分录借贷总额不相等。
    Unbalanced,
    /// 金额相加溢出，或结算依据的时间戳/单价超出 `i64::MAX`。
    Overflow,
    /// 传入的 `HoldId` 与当前未结束冻结的归属令牌不一致。
    HoldMismatch,
    /// 结算依据中包含不受支持的币种（非 `USD`）。
    UnsupportedCurrency,
}

/// 钱包或账本操作失败：业务拒绝或底层存储错误。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WalletError<E> {
    /// 业务规则拒绝。
    Rejected(BillingRejection),
    /// 底层存储失败。
    Storage(E),
}

/// 开户或入账被拒绝的原因。接受哪些币种不在这里规定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FundingRejection {
    /// 该实现不支持传入的币种。
    UnsupportedCurrency,
    /// 入账单号为空字符串。
    EmptyCreditId,
    /// 入账金额为 0。
    ZeroAmount,
    /// 目标账户在该币种下尚未开户。
    NotOpened,
    /// 同一账户与入账单号已以不同金额记过账。
    ConflictingCredit,
    /// 单笔入账或入账后余额与冻结之和超出可表示上限。
    Overflow,
}

/// 开户或入账失败：业务拒绝或底层存储错误。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FundingError<E> {
    /// 业务规则拒绝。
    Rejected(FundingRejection),
    /// 底层存储失败。
    Storage(E),
}

/// 价格版本被拒绝的原因。
///
/// `NoEffectiveVersion`：该查询键在该时刻没有生效版本。
/// `DuplicateEffectiveAt`：同一查询键、同一生效时间已经有一条。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PriceVersionRejection {
    /// 查询键在给定时刻没有生效的版本。
    NoEffectiveVersion,
    /// 同一查询键与生效时刻已存在版本记录。
    DuplicateEffectiveAt,
}

/// 价格版本失败。`Rejected` 是业务拒绝，`Storage` 是存储失败，`E` 由实现定义。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PriceVersionError<E> {
    /// 业务规则拒绝。
    Rejected(PriceVersionRejection),
    /// 底层存储失败。
    Storage(E),
}

/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccountingError {
    /// 访问越界。
    Forbidden,
    /// 重放冲突。
    Conflict,
    /// 超出精度或整数范围。
    Overflow,
    /// 缺原始依据。
    MissingBasis,
    /// 不换汇。
    CurrencyMismatch,
    /// 非法期间或游标。
    InvalidRange,
    /// 读取或写入失败。
    Unavailable,
    /// 版本过期。
    StaleVersion,
    /// 未批准策略。
    Unapproved,
    /// 来源不可信。
    InvalidSource,
}
