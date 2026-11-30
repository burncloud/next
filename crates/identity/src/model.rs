use kernel::model::{AccountId, KeyId, Money};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LimitPeriod {
    Lifetime,
    Daily,
    Monthly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpendLimit {
    pub amount: Money,
    pub period: LimitPeriod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestsPerMinute(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Admission {
    Allowed,
    Throttled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyLimit {
    pub spend: Option<SpendLimit>,
    pub requests_per_minute: Option<RequestsPerMinute>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Principal {
    pub account: AccountId,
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
    pub key: KeyId,
    pub plaintext: KeyPlaintext,
    pub prefix: KeyPrefix,
}

/// 存储侧可见的密钥材料，只有 `KeyId`、哈希和展示用前缀，没有完整明文。实现不得把完整明文写入存储。哈希算法和编码不在本契约里规定。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StoredKey {
    pub key: KeyId,
    pub hash: KeyHash,
    pub prefix: KeyPrefix,
}
