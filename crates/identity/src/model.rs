use kernel::model::{AccountId, KeyId, Money};

/// 密钥消费限额的统计周期。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LimitPeriod {
    /// 密钥全生命周期累计限额。
    Lifetime,
    /// 按 UTC 自然日统计限额。
    Daily,
    /// 按 UTC 自然月统计限额。
    Monthly,
}

/// 密钥的消费金额上限与统计周期。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SpendLimit {
    /// 周期内允许消费的最大金额。
    pub amount: Money,
    /// 限额统计周期。
    pub period: LimitPeriod,
}

impl SpendLimit {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(amount: Money, period: LimitPeriod) -> Self {
        Self { amount, period }
    }
}

/// 密钥每分钟允许通过的最大请求数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct RequestsPerMinute(pub u32);

impl RequestsPerMinute {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }
}

/// 限流器对单次请求的准入判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Admission {
    /// 允许放行并计入窗口计数。
    Allowed,
    /// 达到速率上限，拒绝放行。
    Throttled,
}

/// 单把 API Key 配置的限额集合。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct KeyLimit {
    /// 可选的消费金额限额。
    pub spend: Option<SpendLimit>,
    /// 可选的每分钟请求数限流配置。
    pub requests_per_minute: Option<RequestsPerMinute>,
}

impl KeyLimit {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        spend: Option<SpendLimit>,
        requests_per_minute: Option<RequestsPerMinute>,
    ) -> Self {
        Self {
            spend,
            requests_per_minute,
        }
    }
}

/// 鉴权通过后的调用主体。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Principal {
    /// 归属账户标识。
    pub account: AccountId,
    /// 通过校验的 API Key 标识。
    pub key: KeyId,
}

impl Principal {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(account: AccountId, key: KeyId) -> Self {
        Self { account, key }
    }
}

/// 完整密钥明文。只出现在 `IssuedKey` 里，调用方只有这一次能看到它。故意不实现 `Debug`，防止明文进日志。
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyPlaintext(pub String);

impl KeyPlaintext {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 展示用前缀，不是完整密钥。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct KeyPrefix(pub String);

impl KeyPrefix {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 存储用的密钥哈希。不是完整明文。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct KeyHash(pub String);

impl KeyHash {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 发 key 的一次性结果。完整明文只在 `plaintext` 里出现这一次。故意不实现 `Debug`，防止明文进日志。
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct IssuedKey {
    /// 新签发的密钥标识。
    pub key: KeyId,
    /// 仅此一次返回的完整密钥明文。
    pub plaintext: KeyPlaintext,
    /// 展示用前缀。
    pub prefix: KeyPrefix,
}

impl IssuedKey {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(key: KeyId, plaintext: KeyPlaintext, prefix: KeyPrefix) -> Self {
        Self {
            key,
            plaintext,
            prefix,
        }
    }
}

/// 存储侧可见的密钥材料，只有 `KeyId`、哈希和展示用前缀，没有完整明文。实现不得把完整明文写入存储。哈希算法和编码不在本契约里规定。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct StoredKey {
    /// 密钥标识。
    pub key: KeyId,
    /// 密钥明文哈希。
    pub hash: KeyHash,
    /// 展示用前缀。
    pub prefix: KeyPrefix,
}

impl StoredKey {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(key: KeyId, hash: KeyHash, prefix: KeyPrefix) -> Self {
        Self { key, hash, prefix }
    }
}

use kernel::model::UnixMillis;

/// 仅由受信入口生成。不得记录口令或复用验证凭据。
#[non_exhaustive]
pub struct Registration {
    /// 规范化登录名。
    pub login: String,
    /// 一次性验证材料。
    pub proof: Vec<u8>,
    /// 原开户幂等号。
    pub operation: String,
}

impl Registration {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(login: String, proof: Vec<u8>, operation: String) -> Self {
        Self {
            login,
            proof,
            operation,
        }
    }
}

/// 登录输入。验证材料不得进入诊断输出。
#[non_exhaustive]
pub struct Authentication {
    /// 规范化标识。
    pub login: String,
    /// 凭证适配层输入。
    pub proof: Vec<u8>,
    /// 指定入口。
    pub audience: Audience,
}

impl Authentication {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(login: String, proof: Vec<u8>, audience: Audience) -> Self {
        Self {
            login,
            proof,
            audience,
        }
    }
}

/// 每个会话只供一个入口。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Audience {
    /// 客户。
    Customer,
    /// 运营。
    Operator,
    /// 特权管理。
    Admin,
}

/// 仅登录响应交付一次，服务端按不可逆摘要验证。
#[non_exhaustive]
pub struct SessionSecret {
    /// 随机令牌。
    pub opaque: Vec<u8>,
}

impl SessionSecret {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(opaque: Vec<u8>) -> Self {
        Self { opaque }
    }
}

/// 可信入口核实来源和防伪绑定，拒绝跨入口重放。
#[non_exhaustive]
pub struct SessionCheck {
    /// 当前凭据。
    pub session: SessionSecret,
    /// 接收端。
    pub audience: Audience,
    /// 规范化来源。
    pub origin: String,
    /// 浏览器变更操作的防伪凭据。
    pub csrf: Option<Vec<u8>>,
}

impl SessionCheck {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        session: SessionSecret,
        audience: Audience,
        origin: String,
        csrf: Option<Vec<u8>>,
    ) -> Self {
        Self {
            session,
            audience,
            origin,
            csrf,
        }
    }
}

/// 账户状态。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccountState {
    /// 等待钱包完成。
    Provisioning,
    /// 可用。
    Active,
    /// 禁止旧会话及密钥访问。
    Disabled,
}

/// 由认证服务解析，不能从请求体授予权限。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Membership {
    /// 用户标识。
    pub user: String,
    /// 唯一租户账户。
    pub account: AccountId,
    /// 会话入口。
    pub audience: Audience,
    /// 到达时刻立即失效。
    pub expires: UnixMillis,
    /// 权限版本。
    pub revision: u64,
}

impl Membership {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        user: String,
        account: AccountId,
        audience: Audience,
        expires: UnixMillis,
        revision: u64,
    ) -> Self {
        Self {
            user,
            account,
            audience,
            expires,
            revision,
        }
    }
}

/// 操作授权范围。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Capability {
    /// 查看。
    View,
    /// 密钥。
    Keys,
    /// 客户状态。
    Customers,
    /// 渠道与模型。
    Routing,
    /// 价格。
    Prices,
    /// 资金。
    Funds,
    /// 补结。
    Reconcile,
    /// 修改本账户的路由偏好。
    Preference,
    /// 更改授权。
    Roles,
    /// 审计。
    Audit,
}

/// 不可跨账户或跨操作复用，执行时重查授权版本。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Authorization {
    /// 受信端签发的授权记录号。使用时回查原会话、入口、有效期、授权版本、目标及动作，禁止根据传入字段直接授权。
    pub grant_id: String,
    /// 当前有效主体。
    pub subject: Membership,
    /// 目标账户。
    pub target: AccountId,
    /// 本次授权。
    pub action: Capability,
    /// 不含凭据的关联编号。
    pub audit_id: String,
}

impl Authorization {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        grant_id: String,
        subject: Membership,
        target: AccountId,
        action: Capability,
        audit_id: String,
    ) -> Self {
        Self {
            grant_id,
            subject,
            target,
            action,
            audit_id,
        }
    }
}

/// 登录或授权事件。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AccessRecord {
    /// 未认证时可缺失。
    pub operator: Option<String>,
    /// 目标账户。
    pub target: Option<AccountId>,
    /// 操作名称。
    pub action: String,
    /// 决策结果。
    pub allowed: bool,
    /// 实际发生时间。
    pub at: UnixMillis,
    /// 追踪号。
    pub audit_id: String,
}

impl AccessRecord {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        operator: Option<String>,
        target: Option<AccountId>,
        action: String,
        allowed: bool,
        at: UnixMillis,
        audit_id: String,
    ) -> Self {
        Self {
            operator,
            target,
            action,
            allowed,
            at,
            audit_id,
        }
    }
}
