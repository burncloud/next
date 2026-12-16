/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpsError {
    /// 缺少有效审批。
    Denied,
    /// 无写入权。
    LeaseLost,
    /// 数据版本不兼容。
    Incompatible,
    /// 非隔离环境或对象不符。
    WrongTarget,
    /// 签名、回执或恢复核查不通过。
    Unverified,
    /// 过期或冲突。
    Stale,
    /// 依赖不可用。
    Unavailable,
    /// 交付失败。
    NotDelivered,
}
