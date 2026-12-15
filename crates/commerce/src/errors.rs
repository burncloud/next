/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TradeError {
    /// 无授权。
    Forbidden,
    /// 主体或租户不符。
    WrongParty,
    /// 币种不同。
    CurrencyMismatch,
    /// 无唯一有效合同。
    NoAgreement,
    /// 金额越界。
    Overflow,
    /// 重放不一致。
    DuplicateConflict,
    /// 单据未核实。
    Unverified,
    /// 无法核对。
    Unavailable,
    /// 规则未批准。
    PolicyMissing,
}
