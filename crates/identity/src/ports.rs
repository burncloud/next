use kernel::model::{AccountId, CustomerType, KeyId, UnixMillis};

use crate::errors::KeyLifecycleError;
use crate::model::{Admission, IssuedKey, KeyLimit, Principal, RequestsPerMinute};

/// 请求路径上的 API Key 鉴权与限额查询端口。
pub trait ApiKeys {
    /// 底层校验或查询失败的错误类型。
    type Error;

    /// # Errors
    ///
    /// 校验过程失败时返回 `Self::Error`。密钥不存在、密钥未启用或账号未启用时返回 `Ok(None)`。吊销或禁用后返回 `Ok(None)`。
    fn authenticate(
        &self,
        key: &str,
    ) -> impl core::future::Future<Output = Result<Option<Principal>, Self::Error>> + Send;

    /// # Errors
    ///
    /// 读取限额失败时返回 `Self::Error`。没有这个 `KeyId` 时返回 `Ok(None)`。
    fn limit(
        &self,
        key: &KeyId,
    ) -> impl core::future::Future<Output = Result<Option<KeyLimit>, Self::Error>> + Send;
}

/// 按 API Key 执行滑动窗口限流的端口。
pub trait RateLimiter {
    /// 底层读写限流计数失败的错误类型。
    type Error;

    /// 按密钥统计 `now` 往前 60 秒内放行过的请求数（滑动窗口）。未达 `limit` 时原子地计入本次并返回 `Admission::Allowed`；已达到时返回 `Admission::Throttled`，不计入。
    ///
    /// # Errors
    ///
    /// 读写计数失败时返回 `Self::Error`，不能当成放行。
    fn admit(
        &self,
        key: &KeyId,
        limit: RequestsPerMinute,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Admission, Self::Error>> + Send;
}

/// 发 key、吊销和禁用。不放在请求路径上的 `ApiKeys` 里。
/// 完整明文只由 `issue` 返回一次。存储只见 `StoredKey` 里的哈希和展示用前缀，实现不得把完整明文写入存储。本契约不规定哈希算法或编码。
pub trait KeyLifecycle {
    /// 存储失败。业务拒绝走 `KeyLifecycleError::Rejected`，不放进这个关联类型。
    type Error;

    /// 给 `account` 发一把新 key。完整明文只出现在返回的 `IssuedKey` 里，调用方只有这一次能看到它。
    ///
    /// # Errors
    ///
    /// 账户不存在或当前不能发 key 时返回 `KeyLifecycleError::Rejected(KeyLifecycleRejection::AccountUnavailable)`。存储失败时返回 `KeyLifecycleError::Storage`。
    fn issue(
        &self,
        account: &AccountId,
    ) -> impl core::future::Future<Output = Result<IssuedKey, KeyLifecycleError<Self::Error>>> + Send;

    /// 按 `KeyId` 吊销。吊销后 `ApiKeys::authenticate` 对这把 key 返回 `Ok(None)`。
    ///
    /// # Errors
    ///
    /// 没有这个 `KeyId` 时返回 `KeyLifecycleError::Rejected(KeyLifecycleRejection::UnknownKey)`。已经吊销或已经禁用时返回 `KeyLifecycleError::Rejected(KeyLifecycleRejection::AlreadyInactive)`。存储失败时返回 `KeyLifecycleError::Storage`。
    fn revoke(
        &self,
        key: &KeyId,
    ) -> impl core::future::Future<Output = Result<(), KeyLifecycleError<Self::Error>>> + Send;

    /// 按 `KeyId` 禁用。禁用后 `ApiKeys::authenticate` 对这把 key 返回 `Ok(None)`。
    ///
    /// # Errors
    ///
    /// 没有这个 `KeyId` 时返回 `KeyLifecycleError::Rejected(KeyLifecycleRejection::UnknownKey)`。已经吊销或已经禁用时返回 `KeyLifecycleError::Rejected(KeyLifecycleRejection::AlreadyInactive)`。存储失败时返回 `KeyLifecycleError::Storage`。
    fn disable(
        &self,
        key: &KeyId,
    ) -> impl core::future::Future<Output = Result<(), KeyLifecycleError<Self::Error>>> + Send;
}

/// 读账户设置。客户类型按账户保存，账户下所有 key 统一，不按 key、不按请求。
pub trait CustomerTypes {
    /// 底层读取客户类型失败的错误类型。
    type Error;

    /// 账户没设置过客户类型时返回 `CustomerType::Stable`。
    ///
    /// # Errors
    ///
    /// 读取失败时返回 `Self::Error`，不能当成默认类型。
    fn customer_type(
        &self,
        account: &AccountId,
    ) -> impl core::future::Future<Output = Result<CustomerType, Self::Error>> + Send;
}
