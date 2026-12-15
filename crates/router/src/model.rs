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

use kernel::model::{AccountId, ModelId, RequestId, UnixMillis};

/// 模型名称不能代替适配器选择，必须核对版本及能力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireProtocol {
    /// 聊天消息与终止用量。
    Gpt,
    /// 原生消息、工具和缓存分项。
    Claude,
    /// 候选增量、用量元数据和安全结束原因。
    Gemini,
    /// 推理输出及缓存命中。
    DeepSeek,
    /// 指定版本原生参数和终止状态。
    Glm,
    /// 明确端点和增量选项。
    Qwen,
    /// 具名适配配置，不能通配。
    Compatible(String),
    /// 已通过探活的引擎版本。
    Local(String),
}

/// 使用上架映射核对本次协议。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolProfile {
    /// 显式协议。
    pub protocol: WireProtocol,
    /// 已验证的适配版本。
    pub version: String,
    /// 实际渠道。
    pub channel: ChannelId,
    /// 官网模型。
    pub official: ModelId,
    /// 实际上游模型。
    pub upstream: ModelId,
    /// 流式选项。
    pub streaming: bool,
    /// 已配置上限。
    pub max_output: u64,
}

/// 分开统计各类故障。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// 上游 HTTP 状态。
    Connected(u16),
    /// 建连失败。
    ConnectFailed,
    /// 未收响应头。
    FirstByteTimeout,
    /// 开始转发后断流。
    Interrupted,
    /// 读流超时。
    IdleTimeout,
}

/// 同一次尝试最多一条最终样本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptSample {
    /// 账户。
    pub account: AccountId,
    /// 原请求。
    pub request: RequestId,
    /// 不含密钥的唯一尝试号。
    pub trace: String,
    /// 渠道。
    pub channel: ChannelId,
    /// 官网名。
    pub model: ModelId,
    /// 完成时刻。
    pub at: UnixMillis,
    /// 最终结果。
    pub outcome: Outcome,
    /// 到首个有效内容的时长。
    pub first_content_ms: Option<u64>,
    /// 有效输出时长。
    pub output_ms: Option<u64>,
    /// 可信输出量。
    pub output_tokens: Option<u64>,
}

/// 对外响应不可拼接。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextAttempt {
    /// 下一个尚未尝试的候选。
    Retry,
    /// 透传最近可重试的响应。
    ForwardLast,
    /// 当前响应。
    Respond,
    /// 无可返回响应。
    Fail,
    /// 不切换，继续处理原流或返回中断。
    KeepStream,
}

/// 限同一个请求时点和预留范围。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryContext {
    /// 当前尝试结果。
    pub outcome: Outcome,
    /// 已向客户发送响应头。
    pub headers_sent: bool,
    /// 未尝试候选数。
    pub remaining: u32,
    /// 最近可重试响应状态。
    pub previous_status: Option<u16>,
}
