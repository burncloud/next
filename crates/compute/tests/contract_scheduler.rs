//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use compute::errors::PlacementError;
use compute::model::*;
use kernel::model::*;

use compute::ports::Nodes;

pub fn bind_register<P: Nodes>(port: &P, registration: NodeRegistration) {
    fn check(_: impl core::future::Future<Output = Result<NodeState, PlacementError>> + Send) {}
    check(port.register(registration));
}

pub fn bind_observe<P: Nodes>(port: &P, node: NodeId, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Inventory, PlacementError>> + Send) {}
    check(port.observe(node, now));
}

pub fn bind_heartbeat<P: Nodes>(port: &P, node: NodeId, revision: u64, at: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<NodeState, PlacementError>> + Send) {}
    check(port.heartbeat(node, revision, at));
}

pub fn bind_check_device<P: Nodes>(
    port: &P,
    node: NodeId,
    gpu: String,
    health: Health,
    revision: u64,
) {
    fn check(_: impl core::future::Future<Output = Result<Health, PlacementError>> + Send) {}
    check(port.check_device(node, gpu, health, revision));
}

pub fn bind_maintenance<P: Nodes>(port: &P, node: NodeId, expected: u64, target: NodeState) {
    fn check(_: impl core::future::Future<Output = Result<NodeState, PlacementError>> + Send) {}
    check(port.maintenance(node, expected, target));
}
use compute::ports::Placement;

pub fn bind_reserve<P: Placement>(port: &P, node: NodeId, demand: Demand, revision: u64) {
    fn check(_: impl core::future::Future<Output = Result<Allocation, PlacementError>> + Send) {}
    check(port.reserve(node, demand, revision));
}

pub fn bind_release<P: Placement>(port: &P, owner: Assignment, stop_proof: String) {
    fn check(_: impl core::future::Future<Output = Result<(), PlacementError>> + Send) {}
    check(port.release(owner, stop_proof));
}

#[test]
fn missing_device_samples_are_not_zero() {
    let card = Gpu {
        id: "g".into(),
        architecture: "arch".into(),
        driver: "d".into(),
        total_bytes: 1,
        available_bytes: 0,
        window: Period {
            start: UnixMillis(0),
            end: UnixMillis(1),
        },
        utilization_bps: None,
        temperature_mc: None,
        power_mw: None,
        limit_mw: None,
        health: Health::Unknown,
    };
    assert_ne!(card.utilization_bps, Some(0));
    assert_ne!(card.health, Health::Ready);
}
