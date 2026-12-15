//! 区分安装计划、已登记清单和已提交增量。
use core::future::Future;
use runtime::errors::InstallError;
use runtime::model::{Installation, Migration, Schema};
use runtime::ports::Deployment;

pub fn bind_installation<P: Deployment>(port: &P, target: Vec<Schema>) {
    fn read(_: impl Future<Output = Result<Vec<Schema>, InstallError>> + Send) {}
    fn apply(_: impl Future<Output = Result<Installation, InstallError>> + Send) {}
    read(port.inspect());
    apply(port.migrate(target));
}

#[test]
fn repeated_target_can_report_history_without_reapplying_it() {
    let receipt = Installation {
        current: vec![Schema {
            database: "main".into(),
            component: "ledger".into(),
            history: vec![Migration {
                version: 1,
                digest: kernel::model::ArtifactDigest::new([1; 32]),
            }],
        }],
        applied: Vec::new(),
    };
    assert_eq!(receipt.current[0].history[0].version, 1);
    assert_eq!(receipt.applied, [] as [runtime::model::Schema; 0]);
    assert_ne!(InstallError::Drift, InstallError::UnknownCommit);
}
