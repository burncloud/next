/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LinkError {
    /// 跨租户或驻留限制。
    Forbidden,
    /// 身份错误、过期或已吊销。
    Untrusted,
    /// 旧声明或旧租约。
    Stale,
    /// 没有合规路径。
    NoRoute,
    /// 到达截止时间。
    Deadline,
    /// 缺少可信证据。
    Inconclusive,
    /// 重放冲突。
    Conflict,
    /// 依赖异常。
    Unavailable,
}
