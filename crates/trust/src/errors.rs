/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EvidenceError {
    /// 用途或账户不符。
    WrongScope,
    /// 过期。
    Expired,
    /// 身份失效。
    Revoked,
    /// 签名或度量错误。
    Invalid,
    /// 挑战已消费。
    Replay,
    /// 缺失、乱序或截断。
    Gap,
    /// 无可信来源。
    Unavailable,
    /// 无授权。
    Denied,
}
