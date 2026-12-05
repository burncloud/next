use kernel::model::ModelId;

pub use kernel::model::ChannelId;

/// 一个模型对应一个渠道。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelRoute {
    /// 与查询用的 `ModelId` 逐字相同，是官网模型名，用于对外展示、取价和账单。
    pub model: ModelId,
    /// 该模型所在的渠道。
    pub channel: ChannelId,
    /// 该渠道的上游使用的模型名。发给这个渠道的请求体里的模型名必须改成它，不得用于展示、取价或账单。
    pub upstream_model: ModelId,
}
