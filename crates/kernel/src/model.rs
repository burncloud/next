/// 每个主货币单位对应的最小整数单位数（`10^9` 纳单位）。
pub const MINOR_UNITS_PER_MAJOR: u64 = 1_000_000_000;

/// 账本与计价支持的货币种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Currency {
    /// 美元。
    Usd,
    /// 人民币。
    Cny,
}

/// 非负整数金额，最小单位为 `10^-9` 主货币单位，不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    /// 币种。
    pub currency: Currency,
    /// 以最小单位表示的非负金额。
    pub minor_units: u64,
}

/// 带符号金额，用于可能进入小额负余额的账户可用余额。最小单位同 `Money`（`10^-9`），不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SignedMoney {
    /// 币种。
    pub currency: Currency,
    /// 带符号的最小单位，负值表示透支欠款。
    pub minor_units: i64,
}

/// 账户标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountId(pub String);

/// 单次请求的幂等标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestId(pub String);

/// API Key 标识。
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

/// Unix 纪元以来的 UTC 毫秒时间戳。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnixMillis(pub u64);

/// 账户的客户类型，账户下所有 key 统一。便宜优先只按价格选渠道，稳定优先要求渠道稳定后再按价格选，质量优先按首字延迟和输出速度选渠道、不看价格。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CustomerType {
    /// 便宜优先：只按价格从低到高选渠道。
    Cheapest,
    /// 稳定优先：优先筛选稳定且速度达标的渠道后再按价格选。
    Stable,
    /// 质量优先：按稳定性、首字延迟与输出速度选渠道，不看价格。
    Quality,
}
