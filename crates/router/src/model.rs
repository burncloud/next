use billing::model::ModelUsage;
use kernel::model::{ChannelId, Money};

/// 适配器解析并准备好的上游请求及计量器。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Prepared<M> {
    /// 冻结用的用量上限。
    pub limit: ModelUsage,
    /// 发往上游的原始请求体字节。
    pub upstream_body: Vec<u8>,
    /// 该请求是否为流式响应。
    pub streaming: bool,
    /// 与该请求配对的响应体用量计量器。
    pub meter: M,
}

/// 上游返回的状态码与响应体流。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UpstreamReply<B> {
    /// HTTP 状态码。
    pub status: u16,
    /// 响应体字节流。
    pub body: B,
}

/// 渠道近 1 小时的实测指标，全是整数，不用浮点。
/// `requests` 是计入成功或失败的请求数；`failures` 只算连接失败、超时、5xx、429；客户端 4xx 不计入 `requests`。
/// `ttft_p50_millis` 和 `output_tokens_per_second` 没有样本时是 `None`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChannelMetrics {
    /// 近 1 小时计入统计的请求总数。
    pub requests: u64,
    /// 近 1 小时失败请求数（连接失败、超时、5xx、429）。
    pub failures: u64,
    /// 近 1 小时首字延迟 p50（毫秒）；无样本时为 `None`。
    pub ttft_p50_millis: Option<u64>,
    /// 近 1 小时每秒输出 token 数；无样本时为 `None`。
    pub output_tokens_per_second: Option<u64>,
}

/// 同一官网模型全部渠道近 1 小时的平均值，样本不足时是 `None`。`ttft_p50_millis` 是各渠道 p50 首字延迟的平均。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModelAverages {
    /// 同模型全部渠道 p50 首字延迟平均值（毫秒）；样本不足时为 `None`。
    pub ttft_p50_millis: Option<u64>,
    /// 同模型全部渠道每秒输出 token 平均值；样本不足时为 `None`。
    pub output_tokens_per_second: Option<u64>,
}

/// 一个参与排序的渠道。`price` 是该渠道的售价快照对这次请求的冻结用量上限计出的金额，只用来比较大小。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChannelCandidate {
    /// 候选渠道标识。
    pub channel: ChannelId,
    /// 该渠道按冻结用量上限计出的比较用金额。
    pub price: Money,
    /// 该渠道近 1 小时的实测指标。
    pub metrics: ChannelMetrics,
}

/// 上游在响应头之前失败的两种原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoResponse {
    /// 建立连接失败，未收到响应头。
    ConnectFailed,
    /// 等待响应头超时。
    TimedOut,
}
