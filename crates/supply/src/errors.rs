/// 目录查找被业务拒绝的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogRejection {
    /// 目录中没有对应模型的已上架路由。
    UnknownModel,
}

/// 目录查找失败：业务拒绝或底层存储错误。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CatalogError<E> {
    /// 业务拒绝。
    Rejected(CatalogRejection),
    /// 底层存储读取失败。
    Storage(E),
}
