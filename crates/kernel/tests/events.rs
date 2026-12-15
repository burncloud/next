use kernel::events::ChannelAttemptFailed;
use kernel::model::{ChannelId, RequestId, UnixMillis};
use std::collections::HashSet;

#[test]
fn channel_failure_correlation_preserves_request_channel_and_time() {
    let request = RequestId::new("r".into());
    let primary = ChannelId::new("primary".into());
    let fallback = ChannelId::new("fallback".into());
    let other = RequestId::new("other".into());
    let first = ChannelAttemptFailed::new(&request, &primary, UnixMillis::new(10));
    let mut observations = HashSet::from([first]);
    assert!(!observations.insert(first));
    assert!(observations.insert({
        let mut updated = first;
        updated.channel = &fallback;
        updated
    }));
    assert!(observations.insert({
        let mut updated = first;
        updated.request = &other;
        updated
    }));
    assert!(observations.insert({
        let mut updated = first;
        updated.at = UnixMillis::new(11);
        updated
    }));
}
