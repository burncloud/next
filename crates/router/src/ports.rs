use billing::model::TokenUsage;
use kernel::model::{ChannelId, CustomerType, ModelId};

use crate::model::{ChannelCandidate, ModelAverages, NoResponse, Prepared, UpstreamReply};

/// 异步按块读取上游或响应字节流的端口。
pub trait ByteStream: Send {
    /// 传输层读取失败的错误类型。
    type Error;

    /// 返回 `None` 表示传输层读完，`Some(Err)` 表示读取中断。
    fn next_chunk(
        &mut self,
    ) -> impl core::future::Future<Output = Option<Result<Vec<u8>, Self::Error>>> + Send;
}

/// 增量解析上游响应字节并提取 token 用量的计量器端口。
pub trait UsageMeter: Send {
    /// 协议解析或用量读取失败的错误类型。
    type Error;

    /// 按到达顺序传入上游响应体，字节可以在任意位置切开。返回 `Err` 之后，调用方仍要继续传入后续字节、继续向客户端转发、继续读完上游，不能因此中断；之后的 `feed` 和 `finish` 都返回 `Err`。
    ///
    /// # Errors
    ///
    /// 已传入的字节无法按协议读出用量时返回 `Self::Error`。
    fn feed(&mut self, bytes: &[u8]) -> Result<(), Self::Error>;

    /// 已经读到协议层的结束标记，例如 SSE 的 `[DONE]`，或完整的非流式响应体。
    fn ended(&self) -> bool;

    /// 客户端断开且上游未返回可读 `usage` 时的回退用量估算：输入 token 加已生成的输出 token（`cached_input_tokens` 为 0），由实现按开源 BPE 分词器计数。尚未收到任何有效输出增量时返回 `None`。
    fn generated_usage(&self) -> Option<TokenUsage>;

    /// 上游结束后调用一次，不论是否正常结束。
    ///
    /// # Errors
    ///
    /// 没有用量、用量读不出、缓存命中数大于上游给的输入总数、出现不支持的计费项，或之前的 `feed` 返回过 `Err` 时，返回 `Self::Error`，不能当成 0。
    fn finish(self) -> Result<TokenUsage, Self::Error>;
}

/// 请求协议适配器：解析请求体、估算冻结上限并按渠道改写上游模型名。
pub trait Adapter {
    /// 请求解析或改写失败的错误类型。
    type Error;
    /// 该适配器产出的响应体用量计量器类型。
    type Meter: UsageMeter;

    /// `limit` 是冻结用的用量上限：`cached_input_tokens` 为 0；`output_tokens` 取请求的最大输出，请求没带时取实现给该模型配置的最大输出上限。`upstream_body` 是发给上游的请求体。请求没带 `service_tier` 时按 `default` 写入 `upstream_body`；其他档位是不支持的计费档位。最大输出上限仍不能按默认值估算。
    ///
    /// # Errors
    ///
    /// 请求体读不出来、没配该模型的最大输出上限，或请求了不支持的计费档位或参数时，返回 `Self::Error`，不能按 0、默认值或其他模型估算。
    fn prepare(&self, body: &[u8]) -> Result<Prepared<Self::Meter>, Self::Error>;

    /// 把 `Prepared::upstream_body` 里的模型名改成 `upstream_model`，其余字节和字段不变。
    /// 每个候选渠道调用上游之前各调用一次，`upstream_body` 本身不被改写。
    ///
    /// # Errors
    ///
    /// 请求体读不出来，或里面没有模型名可改时返回 `Self::Error`，不能原样放行。
    fn rewrite_model(
        &self,
        upstream_body: &[u8],
        upstream_model: &ModelId,
    ) -> Result<Vec<u8>, Self::Error>;
}

/// 按渠道向上游发起推理调用的传输端口。
pub trait Upstream {
    /// 调用上游失败或未登记渠道时的错误类型。
    type Error;
    /// 上游返回的响应体字节流类型。
    type Body: ByteStream;

    /// 把已登记渠道上、收到响应头之前的 `call` 错误归类为连接失败或超时。
    /// 未登记渠道返回的错误不得传给本方法。
    fn no_response(&self, error: &Self::Error) -> NoResponse;

    /// 走 `channel` 指定的渠道。非 2xx 不算错误，状态码放在 `UpstreamReply::status`。
    ///
    /// # Errors
    ///
    /// 没有登记这个渠道时返回 `Self::Error`。调用方按内部失败处理（发 `Fault`），不得调用
    /// `no_response`，不得发 `ChannelFailed`。已登记渠道在收到响应头之前失败（连接失败、超时）
    /// 时也返回 `Self::Error`，此时才用 `no_response` 归类。
    fn call(
        &self,
        channel: &ChannelId,
        body: Vec<u8>,
        streaming: bool,
    ) -> impl core::future::Future<Output = Result<UpstreamReply<Self::Body>, Self::Error>> + Send;
}

/// 按客户类型给候选渠道排序。纯计算，不读时钟，不访问存储。
pub trait ChannelRanker {
    /// 返回按优先级从高到低排列的渠道，只含 `candidates` 里的渠道，不重复。
    /// `candidates` 为空时返回空列表，否则返回的列表不为空：
    /// - `CustomerType::Cheapest`：不看稳定与速度，按 `price` 从低到高。
    /// - `CustomerType::Stable`：只留稳定（`requests` 不少于 20 且 `failures` 不超过
    ///   `requests` 的 1%）且 `output_tokens_per_second` 不低于 `averages` 的渠道，按 `price` 从低到高。
    /// - `CustomerType::Quality`：稳定、`ttft_p50_millis` 不高于 `averages`、
    ///   `output_tokens_per_second` 不低于 `averages` 的渠道，先按首字延迟从低到高、再按输出速度从高到低，不看 `price`。
    ///
    /// 速度或首字延迟是 `None` 的渠道，以及 `averages` 里对应项是 `None` 时，该项要求视为不满足。
    /// 第一档没有合格渠道时，`Stable` 和 `Quality` 先放宽到只要求稳定，再放宽到全部候选，放宽后的排序规则不变。
    /// `Quality` 的排序键里，`ttft_p50_millis` 或 `output_tokens_per_second` 是 `None` 的渠道，排在对应项是 `Some` 的渠道之后，每一档都一样，包括放宽之后。
    /// 最后一道平局规则固定为 `ChannelId` 的字符串升序，接在各类型自己的排序键之后：`Cheapest` 和 `Stable` 是 `price` 之后，`Quality` 是首字延迟和输出速度之后。结果固定。
    fn rank(
        &self,
        customer: CustomerType,
        model: &ModelId,
        candidates: &[ChannelCandidate],
        averages: &ModelAverages,
    ) -> Vec<ChannelId>;
}

use crate::errors::RoutingError;
use crate::model::{AttemptSample, ChannelMetrics, NextAttempt, ProtocolProfile, RetryContext};
use kernel::model::UnixMillis;

/// 仅返回匹配模型、服务档位和渠道的已登记适配配置。
pub trait ProtocolRegistry {
    /// 先检查模型与准确的适配版本，拒绝未声明的能力。不得因模型名近似回退。
    ///
    /// # Errors
    /// 违反上述条件返回 `RoutingError`，无法确认结果时不得当作成功。
    fn profile(
        &self,
        channel: ChannelId,
        official: ModelId,
        stream: bool,
    ) -> impl core::future::Future<Output = Result<ProtocolProfile, RoutingError>> + Send;
    /// 发头后不再切换。未发头时仅连接失败、首次超时、429 和 5xx 可重试，普通 4xx 透传。全部失败优先返回最近可重试响应，无响应则失败。
    ///
    /// # Errors
    /// 违反上述条件返回 `RoutingError`，无法确认结果时不得当作成功。
    fn retry(
        &self,
        context: RetryContext,
    ) -> impl core::future::Future<Output = Result<NextAttempt, RoutingError>> + Send;
}

/// 按实际尝试记录。所有一小时窗口严格取结束时刻前 3600000 毫秒开区间，含结束时刻。
pub trait Observations {
    /// 同尝试幂等。连接失败、超时、429 和 5xx 记失败。普通 4xx 不进分母。缺失首段或时长不得写成零。
    ///
    /// # Errors
    /// 违反上述条件返回 `RoutingError`，无法确认结果时不得当作成功。
    fn record(
        &self,
        sample: AttemptSample,
    ) -> impl core::future::Future<Output = Result<(), RoutingError>> + Send;
    /// 按模型与渠道聚合，首段取 P50，速度按有效输出量与耗时折算每秒。缺样本返回未知指标。
    ///
    /// # Errors
    /// 违反上述条件返回 `RoutingError`，无法确认结果时不得当作成功。
    fn metrics(
        &self,
        channel: ChannelId,
        model: ModelId,
        end: UnixMillis,
    ) -> impl core::future::Future<Output = Result<ChannelMetrics, RoutingError>> + Send;
    /// 只统计同模型同窗口的有效观测，禁止混合其他模型、使用未来样本或把未知填为零。
    ///
    /// # Errors
    /// 违反上述条件返回 `RoutingError`，无法确认结果时不得当作成功。
    fn averages(
        &self,
        model: ModelId,
        end: UnixMillis,
    ) -> impl core::future::Future<Output = Result<ModelAverages, RoutingError>> + Send;
}
