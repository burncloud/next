use kernel::model::ModelId;

use crate::errors::CatalogError;
use crate::model::ModelRoute;

/// 按模型标识精确查找单一上架渠道的目录端口。
pub trait Catalog {
    /// 底层存储读取失败的错误类型。
    type Error;

    /// 按 `model` 原样精确匹配到一个渠道。返回的 `ModelRoute::model` 与传入值逐字相同。不做前缀匹配，不把别名改写成另一个模型，也不改选别的渠道。
    ///
    /// # Errors
    ///
    /// 目录里没有这个模型时返回 `CatalogError::Rejected(CatalogRejection::UnknownModel)`。读取目录失败时返回 `CatalogError::Storage`。
    fn lookup(
        &self,
        model: &ModelId,
    ) -> impl core::future::Future<Output = Result<ModelRoute, CatalogError<Self::Error>>> + Send;
}

/// 按官网模型名列出当前已上架的渠道。`Catalog::lookup` 仍只返回一个渠道，两者互不替代。
pub trait Listings {
    /// 底层存储读取失败的错误类型。
    type Error;

    /// 返回 `model` 当前在目录里已上架的全部渠道，每条的 `ModelRoute::model` 与传入值逐字相同。
    /// 渠道不重复，顺序不代表优先级。不做前缀匹配，不把别名改写成另一个模型。
    ///
    /// # Errors
    ///
    /// 目录里没有该模型的已上架渠道时返回 `CatalogError::Rejected(CatalogRejection::UnknownModel)`，
    /// 不返回空列表。读取目录失败时返回 `CatalogError::Storage`。
    fn channels(
        &self,
        model: &ModelId,
    ) -> impl core::future::Future<Output = Result<Vec<ModelRoute>, CatalogError<Self::Error>>> + Send;
}
