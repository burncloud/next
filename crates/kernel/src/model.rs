pub const MINOR_UNITS_PER_MAJOR: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Currency {
    Usd,
    Cny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    pub currency: Currency,
    pub minor_units: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyId(pub String);

/// 管理员入账的单号，在同一个账户内唯一。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CreditId(pub String);

/// 按原样精确匹配，区分大小写，不做前缀或别名回退。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelId(pub String);

/// 渠道标识。
///
/// 只有名字。不含上游地址、密钥或其它下游凭证。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChannelId(pub String);

/// 按原样精确匹配，区分大小写，不做前缀或别名回退。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlatformId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnixMillis(pub u64);

/// 账户的客户类型，账户下所有 key 统一。便宜优先只按价格选渠道，稳定优先要求渠道稳定后再按价格选，质量优先按首字延迟和输出速度选渠道、不看价格。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CustomerType {
    Cheapest,
    Stable,
    Quality,
}
