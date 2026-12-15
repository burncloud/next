use crate::model::{ChannelId, RequestId, UnixMillis};

/// 一个已登记的候选渠道未能完成本次尝试。一次请求可以有多个失败的候选渠道。
///
/// 仅借用关联标识，供路由和运行时在进程内传递。失败分类由上报方另行保存。
/// 这三个字段不是唯一投递标识，不携带渠道地址、凭据或报文。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ChannelAttemptFailed<'a> {
    /// 请求标识。
    pub request: &'a RequestId,
    /// 失败的候选渠道标识。
    pub channel: &'a ChannelId,
    /// 失败发生的 UTC 毫秒时间。
    pub at: UnixMillis,
}

impl<'a> ChannelAttemptFailed<'a> {
    /// 用调用方提供的字段构造记录，保持原值。
    #[must_use]
    pub const fn new(request: &'a RequestId, channel: &'a ChannelId, at: UnixMillis) -> Self {
        Self {
            request,
            channel,
            at,
        }
    }
}
