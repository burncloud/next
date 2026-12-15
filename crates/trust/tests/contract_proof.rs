//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use kernel::model::*;
use trust::errors::EvidenceError;
use trust::model::*;

use trust::ports::Attestation;

pub fn bind_node<P: Attestation>(port: &P, subject: Subject, proof: Envelope, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.node(subject, proof, now));
}

pub fn bind_workload<P: Attestation>(
    port: &P,
    owner: Assignment,
    artifact: ArtifactDigest,
    proof: Envelope,
    now: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.workload(owner, artifact, proof, now));
}

pub fn bind_signature<P: Attestation>(
    port: &P,
    proof: Envelope,
    expected: ArtifactDigest,
    domain: String,
    now: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.signature(proof, expected, domain, now));
}

pub fn bind_attest<P: Attestation>(
    port: &P,
    challenge: Challenge,
    response: Envelope,
    now: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.attest(challenge, response, now));
}

pub fn bind_artifact<P: Attestation>(
    port: &P,
    expected: ArtifactDigest,
    actual: ArtifactDigest,
    manifest: Envelope,
) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.artifact(expected, actual, manifest));
}
use trust::ports::EvidenceLog;

pub fn bind_verify_chain<P: EvidenceLog>(port: &P, items: Vec<ChainItem>, anchor: Anchor) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.verify_chain(items, anchor));
}

pub fn bind_authorize<P: EvidenceLog>(port: &P, access: Access, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.authorize(access, now));
}

pub fn bind_rotate<P: EvidenceLog>(port: &P, access: Access, old_ref: String, new_ref: String) {
    fn check(_: impl core::future::Future<Output = Result<u64, EvidenceError>> + Send) {}
    check(port.rotate(access, old_ref, new_ref));
}

pub fn bind_append<P: EvidenceLog>(port: &P, entry: AuditEntry) {
    fn check(_: impl core::future::Future<Output = Result<ArtifactDigest, EvidenceError>> + Send) {}
    check(port.append(entry));
}

pub fn bind_verify_audit<P: EvidenceLog>(port: &P, records: Vec<AuditEntry>, anchor: Anchor) {
    fn check(_: impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send) {}
    check(port.verify_audit(records, anchor));
}

#[test]
fn unsupported_device_is_not_evidence() {
    assert_ne!(Verdict::Unsupported, Verdict::Verified("proof".into()));
    assert_ne!(Verdict::Unsupported, Verdict::Rejected);
    assert_ne!(EvidenceError::Replay, EvidenceError::Unavailable);
}
