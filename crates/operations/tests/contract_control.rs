//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use kernel::model::*;
use operations::errors::OpsError;
use operations::model::*;

use operations::ports::Observe;

pub fn bind_status<P: Observe>(port: &P, service: String, dependency: Dependency, at: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Status, OpsError>> + Send) {}
    check(port.status(service, dependency, at));
}

pub fn bind_metrics<P: Observe>(port: &P, service: String, period: Period) {
    fn check(_: impl core::future::Future<Output = Result<Performance, OpsError>> + Send) {}
    check(port.metrics(service, period));
}

pub fn bind_alert<P: Observe>(
    port: &P,
    incident: String,
    component: Dependency,
    state: AlertState,
) {
    fn check(_: impl core::future::Future<Output = Result<AlertState, OpsError>> + Send) {}
    check(port.alert(incident, component, state));
}

pub fn bind_diagnose<P: Observe>(port: &P, account: AccountId, request: RequestId) {
    fn check(_: impl core::future::Future<Output = Result<Vec<String>, OpsError>> + Send) {}
    check(port.diagnose(account, request));
}
use operations::ports::Operate;

pub fn bind_restart<P: Operate>(port: &P, intent: Restart) {
    fn check(_: impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send) {}
    check(port.restart(intent));
}

pub fn bind_upgrade<P: Operate>(port: &P, change: Change, signature: String, cohort: String) {
    fn check(_: impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send) {}
    check(port.upgrade(change, signature, cohort));
}

pub fn bind_rollback<P: Operate>(port: &P, change: Change, previous: ArtifactDigest) {
    fn check(_: impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send) {}
    check(port.rollback(change, previous));
}

pub fn bind_backup<P: Operate>(port: &P, change: Change, at: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Backup, OpsError>> + Send) {}
    check(port.backup(change, at));
}

pub fn bind_restore<P: Operate>(port: &P, change: Change, snapshot: Backup) {
    fn check(_: impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send) {}
    check(port.restore(change, snapshot));
}

pub fn bind_configure<P: Operate>(port: &P, change: Change, version: u64) {
    fn check(_: impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send) {}
    check(port.configure(change, version));
}

pub fn bind_audit<P: Operate>(port: &P, operation: String) {
    fn check(_: impl core::future::Future<Output = Result<Vec<OpsAudit>, OpsError>> + Send) {}
    check(port.audit(operation));
}

#[test]
fn delivery_does_not_close_an_incident() {
    assert_ne!(
        AlertState::Delivered,
        AlertState::Acknowledged("operator".into())
    );
    assert_ne!(Condition::Unknown, Condition::Ready);
    assert_ne!(OpsError::LeaseLost, OpsError::Denied);
}

#[test]
fn unknown_observations_are_distinct_from_zero() {
    let snapshot = Performance {
        service: "router".into(),
        window: Period {
            start: UnixMillis(1),
            end: UnixMillis(1001),
        },
        elapsed_ms: 1000,
        concurrency: 0,
        requests: 0,
        successes: 0,
        errors: 0,
        latency_p95_ms: None,
        ttft_p50_ms: None,
        output_milli_tokens_per_second: None,
        cpu_ms: None,
        rss_peak_bytes: None,
        database_connections_peak: Some(0),
        discrepancies: None,
        active: 0,
        pending: Some(2),
        pending_settlement: None,
        retained_until: UnixMillis(2000),
    };
    assert_eq!(snapshot.pending, Some(2));
    assert_ne!(snapshot.pending_settlement, Some(0));
    assert_ne!(snapshot.pending_settlement, snapshot.pending);
    assert_eq!(snapshot.database_connections_peak, Some(0));
    assert_ne!(snapshot.ttft_p50_ms, Some(0));
    assert_ne!(snapshot.discrepancies, Some(vec![]));
}

#[test]
fn readiness_probes_keep_managed_dependencies_distinct() {
    let dependencies = [
        Dependency::Database,
        Dependency::Identity,
        Dependency::Catalog,
        Dependency::Prices,
        Dependency::Billing,
        Dependency::Management,
        Dependency::Upstream,
        Dependency::Worker,
    ];
    for (i, item) in dependencies.iter().enumerate() {
        assert!(!dependencies[..i].contains(item));
    }
}
