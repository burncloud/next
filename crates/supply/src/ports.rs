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

use crate::errors::SupplyError;
use crate::model::{
    Availability, Capacity, CapacityResult, CatalogChange, ChannelId, Platform, Reservation,
    RouteConfig, Snapshot, Supplier,
};
use kernel::model::UnixMillis;

/// 只有授权运营端可以修改，按预期版本原子替换并审计。
pub trait Registry {
    /// 登记或停用供应主体。存在引用时不得物理删除，停用阻断新请求。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn supplier(
        &self,
        record: Supplier,
    ) -> impl core::future::Future<Output = Result<u64, SupplyError>> + Send;
    /// 必须归属有效主体，拒绝未授权改绑。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn platform(
        &self,
        record: Platform,
    ) -> impl core::future::Future<Output = Result<u64, SupplyError>> + Send;
    /// 校验平台和凭据引用。禁用立即影响新请求，已确认用量仍需结算。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn channel(
        &self,
        config: RouteConfig,
    ) -> impl core::future::Future<Output = Result<u64, SupplyError>> + Send;
    /// 先校验新引用，切换后撤回旧版。拒绝内联凭据，失败保留可用版本。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn rotate(
        &self,
        channel: ChannelId,
        expected: u64,
        new_ref: String,
    ) -> impl core::future::Future<Output = Result<u64, SupplyError>> + Send;
    /// 综合主体、开关、健康和配额。未知不得视为无限。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn availability(
        &self,
        channel: ChannelId,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Availability, SupplyError>> + Send;
}

/// 唯一发布目录的刷新端口。
pub trait Discovery {
    /// 从授权来源发现候选。失败、超时或分页遗漏不能伪装成有效空表。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn discover(
        &self,
        channel: ChannelId,
    ) -> impl core::future::Future<Output = Result<Snapshot, SupplyError>> + Send;
    /// 同版同内容重放无变更，残缺、失序、异渠道或同版异值拒绝。仅发布精确映射且有有效价的供给，完整空表只撤本渠道，不按比例猜测。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn publish(
        &self,
        snapshot: Snapshot,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<CatalogChange, SupplyError>> + Send;
    /// 按渠道和官网名精确取上游名。缺失或多义拒绝，账单继续使用官网名。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn mapping(
        &self,
        channel: ChannelId,
        model: ModelId,
    ) -> impl core::future::Future<Output = Result<ModelRoute, SupplyError>> + Send;
}

/// 逐渠道原子分配并发槽与调用额度。
pub trait CapacityControl {
    /// 区分已用、预留和未知状态，不允许过期快照承诺资源。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn capacity(
        &self,
        channel: ChannelId,
    ) -> impl core::future::Future<Output = Result<Capacity, SupplyError>> + Send;
    /// 不得超过物理容量或承诺额度。最后一个槽位仅一个请求成功，同尝试幂等。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn reserve(
        &self,
        intent: Reservation,
    ) -> impl core::future::Future<Output = Result<Reservation, SupplyError>> + Send;
    /// 核对原占用，重复归还不得重复增加额度。到期未明先核实，不能按未使用回退。
    ///
    /// # Errors
    /// 违反上述条件返回 `SupplyError`，无法确认结果时不得当作成功。
    fn finish_attempt(
        &self,
        reservation: Reservation,
        outcome: CapacityResult,
    ) -> impl core::future::Future<Output = Result<Capacity, SupplyError>> + Send;
}
