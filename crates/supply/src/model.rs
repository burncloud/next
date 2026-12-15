use kernel::model::ModelId;

pub use kernel::model::ChannelId;

/// 一个模型对应一个渠道。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ModelRoute {
    /// 与查询用的 `ModelId` 逐字相同，是官网模型名，用于对外展示、取价和账单。
    pub model: ModelId,
    /// 该模型所在的渠道。
    pub channel: ChannelId,
    /// 该渠道的上游使用的模型名。发给这个渠道的请求体里的模型名必须改成它，不得用于展示、取价或账单。
    pub upstream_model: ModelId,
}

impl ModelRoute {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(model: ModelId, channel: ChannelId, upstream_model: ModelId) -> Self {
        Self {
            model,
            channel,
            upstream_model,
        }
    }
}

use kernel::model::{AccountId, PlatformId, RequestId, UnixMillis};

/// 供应主体的版本化记录。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Supplier {
    /// 供应商标识。
    pub id: String,
    /// 是否允许新供给。
    pub enabled: bool,
    /// 当前版本。
    pub revision: u64,
}

impl Supplier {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(id: String, enabled: bool, revision: u64) -> Self {
        Self {
            id,
            enabled,
            revision,
        }
    }
}

/// 平台的唯一归属。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Platform {
    /// 平台。
    pub id: PlatformId,
    /// 已登记供应商。
    pub supplier: String,
    /// 是否允许新供给。
    pub enabled: bool,
    /// 当前版本。
    pub revision: u64,
}

impl Platform {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(id: PlatformId, supplier: String, enabled: bool, revision: u64) -> Self {
        Self {
            id,
            supplier,
            enabled,
            revision,
        }
    }
}

/// 渠道配置仅接受受管凭据引用。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RouteConfig {
    /// 渠道。
    pub channel: ChannelId,
    /// 平台。
    pub platform: PlatformId,
    /// 不含凭据值的引用。
    pub credential_ref: String,
    /// 渠道开关。
    pub enabled: bool,
    /// 当前版本。
    pub revision: u64,
}

impl RouteConfig {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        channel: ChannelId,
        platform: PlatformId,
        credential_ref: String,
        enabled: bool,
        revision: u64,
    ) -> Self {
        Self {
            channel,
            platform,
            credential_ref,
            enabled,
            revision,
        }
    }
}

/// 区分渠道开关、健康和配额。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Availability {
    /// 仅登记。
    Registered,
    /// 可供给。
    Available,
    /// 主体、平台或渠道停用。
    Disabled,
    /// 配额耗尽。
    Exhausted,
    /// 采样缺失或过期。
    Unknown,
}

/// 单一渠道的完整供应清单，旧版本不能覆盖新快照。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Snapshot {
    /// 来源渠道。
    pub channel: ChannelId,
    /// 单调来源序号。
    pub revision: u64,
    /// 授权来源引用。
    pub source: String,
    /// 官网名及精确上游映射。
    pub routes: Vec<ModelRoute>,
    /// 抓取与解析是否完整。
    pub complete: bool,
}

impl Snapshot {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        channel: ChannelId,
        revision: u64,
        source: String,
        routes: Vec<ModelRoute>,
        complete: bool,
    ) -> Self {
        Self {
            channel,
            revision,
            source,
            routes,
            complete,
        }
    }
}

/// 本次原子发布的变更。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CatalogChange {
    /// 新增或更新。
    pub added: Vec<ModelRoute>,
    /// 本渠道下架。
    pub removed: Vec<ModelRoute>,
    /// 生效版本。
    pub revision: u64,
}

impl CatalogChange {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(added: Vec<ModelRoute>, removed: Vec<ModelRoute>, revision: u64) -> Self {
        Self {
            added,
            removed,
            revision,
        }
    }
}

/// 当前物理容量与承诺限额分别记录。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Capacity {
    /// 渠道。
    pub channel: ChannelId,
    /// 物理并发槽位。
    pub physical: Option<u64>,
    /// 购买并发上限。
    pub contracted: Option<u64>,
    /// 剩余调用次数。
    pub remaining: Option<u64>,
    /// 已预留次数。
    pub reserved: u64,
    /// 采样时刻。
    pub at: UnixMillis,
}

impl Capacity {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        channel: ChannelId,
        physical: Option<u64>,
        contracted: Option<u64>,
        remaining: Option<u64>,
        reserved: u64,
        at: UnixMillis,
    ) -> Self {
        Self {
            channel,
            physical,
            contracted,
            remaining,
            reserved,
            at,
        }
    }
}

/// 预留与实际尝试唯一关联。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reservation {
    /// 账户。
    pub account: AccountId,
    /// 原始请求。
    pub request: RequestId,
    /// 渠道。
    pub channel: ChannelId,
    /// 上游尝试标识。
    pub attempt: String,
    /// 租期结束。
    pub expires: UnixMillis,
}

impl Reservation {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(
        account: AccountId,
        request: RequestId,
        channel: ChannelId,
        attempt: String,
        expires: UnixMillis,
    ) -> Self {
        Self {
            account,
            request,
            channel,
            attempt,
            expires,
        }
    }
}

/// 释放槽位与消费调用额度分离。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CapacityResult {
    /// 可核实未发送。
    Unused,
    /// 已执行。
    Consumed,
    /// 未得到终态，保留待核。
    Unknown,
}
