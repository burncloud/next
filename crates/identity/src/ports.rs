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

use crate::errors::AccessError;
use crate::model::{
    AccessRecord, AccountState, Authentication, Authorization, Capability, Membership,
    Registration, SessionCheck, SessionSecret,
};
use kernel::model::{Currency, Period};

/// 注册、登录和即时吊销。
pub trait Sessions {
    /// 先验证身份及防滥用。原幂等号同主体重试只恢复同一钱包。开户未就绪不得返回成功。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn register(
        &self,
        input: Registration,
        currency: Currency,
    ) -> impl core::future::Future<Output = Result<AccountId, AccessError>> + Send;
    /// 仅有效账户登录，失败不披露是否存在。推理密钥不得换会话。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn login(
        &self,
        input: Authentication,
    ) -> impl core::future::Future<Output = Result<SessionSecret, AccessError>> + Send;
    /// 检查当前状态、撤权、有效期、来源与入口。租户取自会话绑定，缺失拒绝。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn resolve(
        &self,
        input: SessionCheck,
    ) -> impl core::future::Future<Output = Result<Membership, AccessError>> + Send;
    /// 注销后所有节点拒绝旧会话。重复注销不得创建新会话。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn logout(
        &self,
        input: SessionCheck,
    ) -> impl core::future::Future<Output = Result<(), AccessError>> + Send;
}

/// 按授权主体、账户、动作复核权限。所有变更需要审计。
pub trait AccessControl {
    /// 按最新角色核权。普通客户只能访问本账户，管理入口也不得超出授予范围。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn authorize(
        &self,
        input: SessionCheck,
        target: AccountId,
        action: Capability,
    ) -> impl core::future::Future<Output = Result<Authorization, AccessError>> + Send;
    /// 仅角色管理员可更新指定租户内的授权。拒绝自提权。撤销后旧授权版本即时失效。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn grant(
        &self,
        auth: Authorization,
        user: String,
        capability: Capability,
        enabled: bool,
    ) -> impl core::future::Future<Output = Result<u64, AccessError>> + Send;
    /// 仅客户管理员可变更目标状态。停用后会话和所有密钥立即拒绝，未开户完成不可启用。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn set_state(
        &self,
        auth: Authorization,
        state: AccountState,
    ) -> impl core::future::Future<Output = Result<u64, AccessError>> + Send;
    /// 核验密钥属于目标账户，拒绝改绑和跨账户读取。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn bind_key(
        &self,
        auth: Authorization,
        key: KeyId,
    ) -> impl core::future::Future<Output = Result<Principal, AccessError>> + Send;
    /// 仅 Keys 授权且密钥属于目标账户方可更新。限额按密钥生效，零即禁止。日月按 UTC 自然周期，累计从纪元起。实际费用完整结算。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn set_limits(
        &self,
        auth: Authorization,
        key: KeyId,
        limits: KeyLimit,
    ) -> impl core::future::Future<Output = Result<u64, AccessError>> + Send;
    /// 仅 Preference 授权且目标为本人账户。账户所有密钥共享一个策略版本，变更只影响新请求。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn set_preference(
        &self,
        auth: Authorization,
        preference: CustomerType,
    ) -> impl core::future::Future<Output = Result<u64, AccessError>> + Send;
    /// 只读原始授权范围内的记录。含拒绝事件和变更人，严禁回传口令和密钥。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccessError`，无法确认结果时不得当作成功。
    fn audit(
        &self,
        auth: Authorization,
        period: Period,
    ) -> impl core::future::Future<Output = Result<Vec<AccessRecord>, AccessError>> + Send;
}

/// 带操作号的签发入口。旧的 `KeyLifecycle::issue` 不能单独保证跨进程重试安全。
/// 账户取自有效客户会话。操作号按原字节比较，不能在该账户内复用，吊销后仍保留去重记录。
pub trait KeyIssuance {
    /// 在同一事务内核当前权限、登记操作号和密钥标识、保存密钥摘要。仅首次提交成功返回一次明文。
    ///
    /// # Errors
    /// 同一账户同号并发仅一个成功，其余返回 `AccessError::Conflict`。提交结果未知返回
    /// `AccessError::Unavailable`，先按原操作号查证，不得改号自动重发。拒绝失效会话和非法来源。
    fn issue_once(
        &self,
        session: SessionCheck,
        operation: String,
    ) -> impl core::future::Future<Output = Result<IssuedKey, AccessError>> + Send;

    /// 按当前会话所属账户和原操作号只读核对。仅返回已提交的标识，绝不返回密钥、摘要或前缀。
    /// 未登记返回 None，不表示另一个尚未到达的请求不能提交。需要重试时仍沿用同一操作号。
    ///
    /// # Errors
    /// 拒绝失效会话、越权和非法来源。写入未决或无法确认时返回错误，不得伪报未登记。
    fn receipt(
        &self,
        session: SessionCheck,
        operation: String,
    ) -> impl core::future::Future<Output = Result<Option<KeyId>, AccessError>> + Send;
}
