/// 目录查找被业务拒绝的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CatalogRejection {
    /// 目录中没有对应模型的已上架路由。
    UnknownModel,
}

/// 目录查找失败：业务拒绝或底层存储错误。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CatalogError<E> {
    /// 业务拒绝。
    Rejected(CatalogRejection),
    /// 底层存储读取失败。
    Storage(E),
}

/// 拒绝结果不代表副作用已提交。状态不明时先按原标识核实，不能换号重放。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SupplyError {
    /// 无有效归属。
    MissingParent,
    /// 映射缺失或跨渠道。
    InvalidMapping,
    /// 凭据或数据源未获准。
    Untrusted,
    /// 旧版本。
    Stale,
    /// 抓取不完整。
    Incomplete,
    /// 无有效售价。
    NoPrice,
    /// 不可提供服务。
    Unavailable,
    /// 额度不足。
    Exhausted,
    /// 重复号内容冲突。
    Conflict,
}
