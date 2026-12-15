//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use kernel::model::*;
use network::errors::LinkError;
use network::model::*;

use network::ports::Connections;

pub fn bind_discover<P: Connections>(port: &P, account: AccountId, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Vec<Peer>, LinkError>> + Send) {}
    check(port.discover(account, now));
}

pub fn bind_authenticate<P: Connections>(port: &P, link: Link, challenge: Vec<u8>) {
    fn check(_: impl core::future::Future<Output = Result<Session, LinkError>> + Send) {}
    check(port.authenticate(link, challenge));
}

pub fn bind_connect<P: Connections>(port: &P, link: Link, attempts: u32, relay: Option<NodeId>) {
    fn check(_: impl core::future::Future<Output = Result<Session, LinkError>> + Send) {}
    check(port.connect(link, attempts, relay));
}

pub fn bind_renew<P: Connections>(port: &P, session: Session, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Session, LinkError>> + Send) {}
    check(port.renew(session, now));
}

pub fn bind_measure<P: Connections>(
    port: &P,
    session: Session,
    byte_budget: u64,
    until: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<LinkSample, LinkError>> + Send) {}
    check(port.measure(session, byte_budget, until));
}

pub fn bind_affinity<P: Connections>(
    port: &P,
    link: Link,
    digest: ArtifactDigest,
    approval: Option<String>,
) {
    fn check(_: impl core::future::Future<Output = Result<Affinity, LinkError>> + Send) {}
    check(port.affinity(link, digest, approval));
}
use network::ports::Execution;

pub fn bind_claim<P: Execution>(
    port: &P,
    session: Session,
    owner: Assignment,
    request: RequestId,
    until: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<TaskState, LinkError>> + Send) {}
    check(port.claim(session, owner, request, until));
}

pub fn bind_observe<P: Execution>(port: &P, owner: Assignment, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<TaskState, LinkError>> + Send) {}
    check(port.observe(owner, now));
}

pub fn bind_complete<P: Execution>(
    port: &P,
    session: Session,
    owner: Assignment,
    result: ArtifactDigest,
) {
    fn check(_: impl core::future::Future<Output = Result<TaskState, LinkError>> + Send) {}
    check(port.complete(session, owner, result));
}

pub fn bind_recover<P: Execution>(port: &P, owner: Assignment, proof: String) {
    fn check(_: impl core::future::Future<Output = Result<TaskState, LinkError>> + Send) {}
    check(port.recover(owner, proof));
}

#[test]
fn address_families_and_lease_loss_remain_explicit() {
    assert_ne!(Address::V4([0; 4]), Address::V6([0; 16]));
    let owner = Assignment {
        account: AccountId("a".into()),
        workload: WorkloadId("w".into()),
        node: NodeId("n".into()),
        epoch: LeaseEpoch(1),
    };
    assert_ne!(TaskState::Unknown(owner), TaskState::NotExecuted);
}
