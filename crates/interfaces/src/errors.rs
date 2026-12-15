/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InterfaceError {
    /// 未登录或失效。
    Unauthenticated,
    /// 入口或操作越权。
    Forbidden,
    /// 参数或来源错误。
    InvalidInput,
    /// 身份层 `AccessError::RateLimited` 或服务入口限流，对应 HTTP 429。
    /// SDK、命令行和终端均保留此分类，不能自动更换操作号重放写操作。
    RateLimited,
    /// 重复或并发冲突。
    Conflict,
    /// 无有效审批。
    ApprovalRequired,
    /// 暂缓能力。
    Disabled,
    /// 缺少依赖，不能伪造空数据。
    Unavailable,
}
