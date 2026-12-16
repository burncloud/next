use kernel::events::ChannelAttemptFailed;
use kernel::model::{ChannelId, RequestId, UnixMillis};
use std::collections::HashSet;

#[test]
fn channel_failure_correlation_preserves_request_channel_and_time() {
    let request = RequestId("r".into());
    let primary = ChannelId("primary".into());
    let fallback = ChannelId("fallback".into());
    let other = RequestId("other".into());
    let first = ChannelAttemptFailed {
        request: &request,
        channel: &primary,
        at: UnixMillis(10),
    };
    let mut observations = HashSet::from([first]);
    assert!(!observations.insert(first));
    assert!(observations.insert(ChannelAttemptFailed {
        channel: &fallback,
        ..first
    }));
    assert!(observations.insert(ChannelAttemptFailed {
        request: &other,
        ..first
    }));
    assert!(observations.insert(ChannelAttemptFailed {
        at: UnixMillis(11),
        ..first
    }));
}
