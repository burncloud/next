//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use kernel::model::*;
use router::errors::RoutingError;
use router::model::*;

use router::ports::ProtocolRegistry;

pub fn bind_profile<P: ProtocolRegistry>(
    port: &P,
    channel: ChannelId,
    official: ModelId,
    stream: bool,
) {
    fn check(_: impl core::future::Future<Output = Result<ProtocolProfile, RoutingError>> + Send) {}
    check(port.profile(channel, official, stream));
}

pub fn bind_retry<P: ProtocolRegistry>(port: &P, context: RetryContext) {
    fn check(_: impl core::future::Future<Output = Result<NextAttempt, RoutingError>> + Send) {}
    check(port.retry(context));
}
use router::ports::Observations;

pub fn bind_record<P: Observations>(port: &P, sample: AttemptSample) {
    fn check(_: impl core::future::Future<Output = Result<(), RoutingError>> + Send) {}
    check(port.record(sample));
}

pub fn bind_metrics<P: Observations>(
    port: &P,
    channel: ChannelId,
    model: ModelId,
    end: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<ChannelMetrics, RoutingError>> + Send) {}
    check(port.metrics(channel, model, end));
}

pub fn bind_averages<P: Observations>(port: &P, model: ModelId, end: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<ModelAverages, RoutingError>> + Send) {}
    check(port.averages(model, end));
}

#[test]
fn wire_families_and_failure_classes_are_not_aliases() {
    let profiles = [
        WireProtocol::Gpt,
        WireProtocol::Claude,
        WireProtocol::Gemini,
        WireProtocol::DeepSeek,
        WireProtocol::Glm,
        WireProtocol::Qwen,
        WireProtocol::Compatible("vendor".into()),
        WireProtocol::Local("engine".into()),
    ];
    for (i, v) in profiles.iter().enumerate() {
        assert!(!profiles[..i].contains(v));
    }
    assert_ne!(Outcome::FirstByteTimeout, Outcome::IdleTimeout);
    assert_ne!(NextAttempt::KeepStream, NextAttempt::Retry);
}
