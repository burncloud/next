/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeploymentError {
    /// 来源或租户无权访问。
    NotTrusted,
    /// 清单或分片损坏。
    DigestMismatch,
    /// 版本已变。
    SourceChanged,
    /// 仍被占用。
    Busy,
    /// 引擎或硬件不匹配。
    Incompatible,
    /// 资源或可表示范围不足。
    Insufficient,
    /// 旧代次。
    Stale,
    /// 未完成探活或发布前校验。
    NotReady,
    /// 启动超时。
    Deadline,
    /// 引擎或存储异常。
    Unavailable,
}
