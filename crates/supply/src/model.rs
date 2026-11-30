use kernel::model::ModelId;

pub use kernel::model::ChannelId;

/// 一个模型对应一个渠道。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelRoute {
    /// 与查询用的 `ModelId` 逐字相同。
    pub model: ModelId,
    /// 该模型所在的渠道。
    pub channel: ChannelId,
}
