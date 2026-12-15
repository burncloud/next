//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use compute::model::{Allocation, Inventory};
use inference::errors::DeploymentError;
use inference::model::*;
use kernel::model::*;

use inference::ports::Artifacts;

pub fn bind_search<P: Artifacts>(port: &P, account: AccountId, query: String) {
    fn check(_: impl core::future::Future<Output = Result<Vec<Artifact>, DeploymentError>> + Send) {
    }
    check(port.search(account, query));
}

pub fn bind_pin<P: Artifacts>(port: &P, account: AccountId, artifact: Artifact) {
    fn check(_: impl core::future::Future<Output = Result<Artifact, DeploymentError>> + Send) {}
    check(port.pin(account, artifact));
}

pub fn bind_download<P: Artifacts>(
    port: &P,
    account: AccountId,
    artifact: Artifact,
    resume: Option<Checkpoint>,
) {
    fn check(
        _: impl core::future::Future<Output = Result<ArtifactDigest, DeploymentError>> + Send,
    ) {
    }
    check(port.download(account, artifact, resume));
}

pub fn bind_verify<P: Artifacts>(port: &P, artifact: Artifact, observed: Vec<ArtifactDigest>) {
    fn check(
        _: impl core::future::Future<Output = Result<ArtifactDigest, DeploymentError>> + Send,
    ) {
    }
    check(port.verify(artifact, observed));
}

pub fn bind_cache<P: Artifacts>(
    port: &P,
    account: AccountId,
    digest: ArtifactDigest,
    action: CacheAction,
    reference: String,
) {
    fn check(_: impl core::future::Future<Output = Result<u64, DeploymentError>> + Send) {}
    check(port.cache(account, digest, action, reference));
}
use inference::ports::Engines;

pub fn bind_compatible<P: Engines>(
    port: &P,
    artifact: Artifact,
    engine: EngineProfile,
    host: Inventory,
) {
    fn check(_: impl core::future::Future<Output = Result<bool, DeploymentError>> + Send) {}
    check(port.compatible(artifact, engine, host));
}

pub fn bind_estimate<P: Engines>(
    port: &P,
    artifact: Artifact,
    engine: EngineProfile,
    context_tokens: u64,
    concurrency: u32,
) {
    fn check(_: impl core::future::Future<Output = Result<Budget, DeploymentError>> + Send) {}
    check(port.estimate(artifact, engine, context_tokens, concurrency));
}

pub fn bind_start<P: Engines>(
    port: &P,
    deployment: Deployment,
    allocation: Allocation,
    deadline: UnixMillis,
) {
    fn check(_: impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send) {}
    check(port.start(deployment, allocation, deadline));
}

pub fn bind_probe<P: Engines>(port: &P, deployment: Deployment) {
    fn check(_: impl core::future::Future<Output = Result<Probe, DeploymentError>> + Send) {}
    check(port.probe(deployment));
}

pub fn bind_publish<P: Engines>(
    port: &P,
    deployment: Deployment,
    proof: Probe,
    channel: ChannelId,
) {
    fn check(_: impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send) {}
    check(port.publish(deployment, proof, channel));
}

pub fn bind_reconcile<P: Engines>(port: &P, desired: Deployment, observed: Phase) {
    fn check(_: impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send) {}
    check(port.reconcile(desired, observed));
}

pub fn bind_stop<P: Engines>(port: &P, deployment: Deployment, deadline: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send) {}
    check(port.stop(deployment, deadline));
}

#[test]
fn preparation_and_readiness_are_distinct() {
    assert_ne!(Phase::Prepared, Phase::Ready);
    assert_ne!(Phase::Draining, Phase::Stopped);
    assert_ne!(
        DeploymentError::SourceChanged,
        DeploymentError::DigestMismatch
    );
}

pub fn bind_checkpoint<P: Artifacts>(
    port: &P,
    account: AccountId,
    artifact: Artifact,
    chunk_index: u32,
) {
    fn check(
        _: impl core::future::Future<Output = Result<Option<Checkpoint>, DeploymentError>> + Send,
    ) {
    }
    check(port.checkpoint(account, artifact, chunk_index));
}
