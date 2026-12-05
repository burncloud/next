use billing::model::ModelUsage;
use kernel::model::{ChannelId, Money};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Prepared<M> {
    /// 冻结用的用量上限。
    pub limit: ModelUsage,
    pub upstream_body: Vec<u8>,
    pub streaming: bool,
    pub meter: M,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UpstreamReply<B> {
    pub status: u16,
    pub body: B,
}

/// 渠道近 1 小时的实测指标，全是整数，不用浮点。
/// `requests` 是计入成功或失败的请求数；`failures` 只算连接失败、超时、5xx、429；客户端 4xx 不计入 `requests`。
/// `ttft_p50_millis` 和 `output_tokens_per_second` 没有样本时是 `None`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChannelMetrics {
    pub requests: u64,
    pub failures: u64,
    pub ttft_p50_millis: Option<u64>,
    pub output_tokens_per_second: Option<u64>,
}

/// 同一官网模型全部渠道近 1 小时的平均值，样本不足时是 `None`。`ttft_p50_millis` 是各渠道 p50 首字延迟的平均。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModelAverages {
    pub ttft_p50_millis: Option<u64>,
    pub output_tokens_per_second: Option<u64>,
}

/// 一个参与排序的渠道。`price` 是该渠道的售价快照对这次请求的冻结用量上限计出的金额，只用来比较大小。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChannelCandidate {
    pub channel: ChannelId,
    pub price: Money,
    pub metrics: ChannelMetrics,
}

/// 上游在响应头之前失败的两种原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoResponse {
    ConnectFailed,
    TimedOut,
}
