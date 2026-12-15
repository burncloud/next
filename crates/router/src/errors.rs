/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutingError {
    /// 未上架。
    Unlisted,
    /// 不支持的能力。
    Unsupported,
    /// 非法响应。
    InvalidStatus,
    /// 缺失上限。
    MissingLimit,
    /// 重复标识内容冲突。
    DuplicateSample,
    /// 写入失败。
    LostSample,
    /// 依赖不可用。
    Unavailable,
}
