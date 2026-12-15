/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlacementError {
    /// 节点身份不可信。
    Identity,
    /// 旧代次或过时观测。
    Stale,
    /// 资源不足。
    Insufficient,
    /// 引擎不兼容。
    Incompatible,
    /// 异常设备。
    Quarantined,
    /// 不接新任务。
    Unavailable,
    /// 重复分配或旧持有者。
    Conflict,
    /// 未完成排空。
    Busy,
}
