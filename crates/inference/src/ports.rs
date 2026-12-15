use crate::errors::DeploymentError;
use crate::model::{
    Artifact, Budget, CacheAction, Checkpoint, Deployment, EngineProfile, Phase, Probe,
};
use compute::model::{Allocation, Inventory};
use kernel::model::{AccountId, ArtifactDigest, ChannelId, UnixMillis};

/// 搜索与运行时供给目录分开。
pub trait Artifacts {
    /// 由原租户按锁定制品及分片查询最后已验证的前缀，无记录返回空。
    ///
    /// # Errors
    /// 跨租户、旧版本或越界分片拒绝，不泄露其他租户的缓存情况。
    fn checkpoint(
        &self,
        account: AccountId,
        artifact: Artifact,
        part: u32,
    ) -> impl core::future::Future<Output = Result<Option<Checkpoint>, DeploymentError>> + Send;

    /// 只返回授权源的候选。不得自动信任同名模型。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn search(
        &self,
        account: AccountId,
        query: String,
    ) -> impl core::future::Future<Output = Result<Vec<Artifact>, DeploymentError>> + Send;
    /// 固定来源、版本、清单摘要和分片顺序。版本缺失、空清单或模糊匹配拒绝。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn pin(
        &self,
        account: AccountId,
        artifact: Artifact,
    ) -> impl core::future::Future<Output = Result<Artifact, DeploymentError>> + Send;
    /// 同一摘要并发去重。续传必须重验版本及前缀。逐片校验后再原子发布，半成品不可见。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn download(
        &self,
        account: AccountId,
        artifact: Artifact,
        resume: Option<Checkpoint>,
    ) -> impl core::future::Future<Output = Result<ArtifactDigest, DeploymentError>> + Send;
    /// 用可信清单验全体分片、数量与顺序，错误不得启动。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn verify(
        &self,
        artifact: Artifact,
        observed: Vec<ArtifactDigest>,
    ) -> impl core::future::Future<Output = Result<ArtifactDigest, DeploymentError>> + Send;
    /// 校验租户与唯一引用号，重复释放无副作用。只清理无人引用且不在准备中的数据。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn cache(
        &self,
        account: AccountId,
        digest: ArtifactDigest,
        action: CacheAction,
        reference: String,
    ) -> impl core::future::Future<Output = Result<u64, DeploymentError>> + Send;
}

/// 以原分配为唯一执行授权，失败时保留回收依据。
pub trait Engines {
    /// 逐项核对精度、架构、驱动及协议。未知能力不通过。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn compatible(
        &self,
        artifact: Artifact,
        engine: EngineProfile,
        host: Inventory,
    ) -> impl core::future::Future<Output = Result<bool, DeploymentError>> + Send;
    /// 分项计算，拒绝无效并发、上下文与溢出。估算不等于已分配。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn estimate(
        &self,
        artifact: Artifact,
        engine: EngineProfile,
        context_tokens: u64,
        concurrency: u32,
    ) -> impl core::future::Future<Output = Result<Budget, DeploymentError>> + Send;
    /// 校验原代次、存储及显存。启动失败或超时隔离残留进程，确认停止后释放资源。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn start(
        &self,
        deployment: Deployment,
        allocation: Allocation,
        deadline: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send;
    /// 必须验证指定制品的实际推理，不能仅判端口存活。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn probe(
        &self,
        deployment: Deployment,
    ) -> impl core::future::Future<Output = Result<Probe, DeploymentError>> + Send;
    /// 验证受信最新探测、准确映射和有效价格。只在同代次发布一次。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn publish(
        &self,
        deployment: Deployment,
        proof: Probe,
        channel: ChannelId,
    ) -> impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send;
    /// 恢复后按实际状态从第一个未完成阶段继续，禁止重复启动或重放已确认操作。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn reconcile(
        &self,
        desired: Deployment,
        observed: Phase,
    ) -> impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send;
    /// 先撤销路由再排空。超时保留未决，引擎按原持有者、部署代次和权威停止回执调用 compute 的 release，回收成功后才能返回 Stopped。重启必须重新探活。
    ///
    /// # Errors
    /// 违反上述条件返回 `DeploymentError`，无法确认结果时不得当作成功。
    fn stop(
        &self,
        deployment: Deployment,
        deadline: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Phase, DeploymentError>> + Send;
}
