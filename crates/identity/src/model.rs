use kernel::model::{AccountId, KeyId, Money};

/// 密钥消费限额的统计周期。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
pub struct SpendLimit {
    /// 周期内允许消费的最大金额。
    pub amount: Money,
    /// 限额统计周期。
    pub period: LimitPeriod,
}

/// 密钥每分钟允许通过的最大请求数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestsPerMinute(pub u32);

/// 限流器对单次请求的准入判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Admission {
    /// 允许放行并计入窗口计数。
    Allowed,
    /// 达到速率上限，拒绝放行。
    Throttled,
}

/// 单把 API Key 配置的限额集合。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyLimit {
    /// 可选的消费金额限额。
    pub spend: Option<SpendLimit>,
    /// 可选的每分钟请求数限流配置。
    pub requests_per_minute: Option<RequestsPerMinute>,
}

/// 鉴权通过后的调用主体。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Principal {
    /// 归属账户标识。
    pub account: AccountId,
    /// 通过校验的 API Key 标识。
    pub key: KeyId,
}

/// 完整密钥明文。只出现在 `IssuedKey` 里，调用方只有这一次能看到它。故意不实现 `Debug`，防止明文进日志。
#[derive(Clone, PartialEq, Eq)]
pub struct KeyPlaintext(pub String);

/// 展示用前缀，不是完整密钥。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyPrefix(pub String);

/// 存储用的密钥哈希。不是完整明文。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyHash(pub String);

/// 发 key 的一次性结果。完整明文只在 `plaintext` 里出现这一次。故意不实现 `Debug`，防止明文进日志。
#[derive(Clone, PartialEq, Eq)]
pub struct IssuedKey {
    /// 新签发的密钥标识。
    pub key: KeyId,
    /// 仅此一次返回的完整密钥明文。
    pub plaintext: KeyPlaintext,
    /// 展示用前缀。
    pub prefix: KeyPrefix,
}

/// 存储侧可见的密钥材料，只有 `KeyId`、哈希和展示用前缀，没有完整明文。实现不得把完整明文写入存储。哈希算法和编码不在本契约里规定。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StoredKey {
    /// 密钥标识。
    pub key: KeyId,
    /// 密钥明文哈希。
    pub hash: KeyHash,
    /// 展示用前缀。
    pub prefix: KeyPrefix,
}
