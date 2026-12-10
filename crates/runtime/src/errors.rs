use billing::errors::WalletError;

/// 请求在网关编排入口被业务拒绝的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rejection {
    /// 未通过 API Key 鉴权。
    Unauthenticated,
    /// 密钥限额查询时找不到对应密钥。
    UnknownKey,
    /// 触发密钥速率限制。
    RateLimited,
    /// 同一账户与请求号已冻结或已结算。
    DuplicateRequest,
    /// 余额、限额或金额币种不一致。
    CurrencyMismatch,
    /// 超过密钥消费限额。
    LimitExceeded,
    /// 账户可用余额不足或已为负余额。
    InsufficientBalance,
}

/// 对账失败。`Wallet` 是 `Wallet::settle` 或 `Wallet::release` 的原样结果，其中令牌不符为 `BillingRejection::HoldMismatch`，不结算、不释放。`AlreadySettled` 与 `AlreadyReleased` 表示这笔冻结已经结束，之后不得再出现在挂起名单里。其余拒绝和存储失败不改名单。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReconcileError<E> {
    /// 目标账户与请求不在挂起对账名单中。
    NotSuspended,
    /// 对账动作与该挂起项允许的动作不匹配。
    WrongAction,
    /// `SettleUnfinished` 传入的补结金额与名单记录不一致。
    AmountChanged,
    /// 显式结算时缺少有效价格。
    MissingPrice,
    /// 显式结算时单价或金额为 0（不允许按 0 结算）。
    ZeroPrice,
    /// 透传钱包层 `settle` 或 `release` 返回的错误。
    Wallet(WalletError<E>),
}
