/// 每个主货币单位对应的最小整数单位数（`10^9` 纳单位）。
pub const MINOR_UNITS_PER_MAJOR: u64 = 1_000_000_000;

/// 账本与计价支持的货币种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Currency {
    /// 美元。
    Usd,
    /// 人民币。
    Cny,
}

/// 非负整数金额，最小单位为 `10^-9` 主货币单位，不用浮点。
///
/// 传入浮点金额会丢失最小单位。
///
/// ```compile_fail,E0308
/// use kernel::model::{Currency, Money};
/// let _ = Money::new(Currency::Usd, 1.5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Money {
    /// 币种。
    pub currency: Currency,
    /// 以最小单位表示的非负金额。
    pub minor_units: u64,
}

impl Money {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(currency: Currency, minor_units: u64) -> Self {
        Self {
            currency,
            minor_units,
        }
    }
}

/// 带符号金额，用于可能进入小额负余额的账户可用余额。最小单位同 `Money`（`10^-9`），不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SignedMoney {
    /// 币种。
    pub currency: Currency,
    /// 带符号的最小单位，负值表示透支欠款。
    pub minor_units: i64,
}

impl SignedMoney {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(currency: Currency, minor_units: i64) -> Self {
        Self {
            currency,
            minor_units,
        }
    }
}

/// 账户标识。
///
/// 主体和工作负载不能互换。
///
/// ```compile_fail,E0308
/// use kernel::model::{AccountId, WorkloadId};
/// let _: AccountId = WorkloadId::new("x".into());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct AccountId(pub String);

impl AccountId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 单次请求的幂等标识。
///
/// 同样的文本不能把充值单替换成请求号。
///
/// ```compile_fail,E0308
/// use kernel::model::{CreditId, RequestId};
/// let _: RequestId = CreditId::new(String::from("ref"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct RequestId(pub String);

impl RequestId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// API Key 标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct KeyId(pub String);

impl KeyId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 管理员入账的单号，在同一个账户内唯一。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct CreditId(pub String);

impl CreditId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 按原样精确匹配，区分大小写，不做前缀或别名回退。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ModelId(pub String);

impl ModelId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 渠道标识。
///
/// 只有名字。不含上游地址、密钥或其它下游凭证。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ChannelId(pub String);

impl ChannelId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 按原样精确匹配，区分大小写，不做前缀或别名回退。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PlatformId(pub String);

impl PlatformId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// Unix 纪元以来的 UTC 毫秒时间戳。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub struct UnixMillis(pub u64);

impl UnixMillis {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

/// 账户的客户类型，账户下所有 key 统一。便宜优先只按价格选渠道，稳定优先要求渠道稳定后再按价格选，质量优先按首字延迟和输出速度选渠道、不看价格。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CustomerType {
    /// 便宜优先：只按价格从低到高选渠道。
    Cheapest,
    /// 稳定优先：优先筛选稳定且速度达标的渠道后再按价格选。
    Stable,
    /// 质量优先：按稳定性、首字延迟与输出速度选渠道，不看价格。
    Quality,
}

/// 不含密钥的节点标识。必须与租户及当前租期同时核对。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct NodeId(pub String);

impl NodeId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 一次逻辑工作负载，重派保持不变。不得用它代替请求号进行收费。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct WorkloadId(pub String);

impl WorkloadId {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }
}

/// 租约单调代次。撤销后的旧代次不能再次提交结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct LeaseEpoch(pub u64);

impl LeaseEpoch {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

/// 工作负载归属，跨节点接管需同一账户、工作负载和更新的代次。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Assignment {
    /// 由可信身份上下文提供的账户边界。
    pub account: AccountId,
    /// 原工作负载。
    pub workload: WorkloadId,
    /// 唯一执行节点。
    pub node: NodeId,
    /// 当前持有者的代次。
    pub epoch: LeaseEpoch,
}

impl Assignment {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        account: AccountId,
        workload: WorkloadId,
        node: NodeId,
        epoch: LeaseEpoch,
    ) -> Self {
        Self {
            account,
            workload,
            node,
            epoch,
        }
    }
}

/// 可信清单固定的 SHA-256 内容摘要，摘要本身不证明来源可信。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ArtifactDigest(pub [u8; 32]);

impl ArtifactDigest {
    /// 封装原值，不进行转换。
    #[must_use]
    pub const fn new(value: [u8; 32]) -> Self {
        Self(value)
    }
}

/// 统一按 UTC 毫秒使用左闭右开区间，入口必须拒绝起点不早于终点的范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Period {
    /// 包含起点。
    pub start: UnixMillis,
    /// 不含终点。
    pub end: UnixMillis,
}

impl Period {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(start: UnixMillis, end: UnixMillis) -> Self {
        Self { start, end }
    }
}
