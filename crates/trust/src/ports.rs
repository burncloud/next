use crate::errors::EvidenceError;
use crate::model::{Access, Anchor, AuditEntry, ChainItem, Challenge, Envelope, Subject, Verdict};
use kernel::model::{ArtifactDigest, Assignment, UnixMillis};

/// 明确区分身份、字节一致、远程度量及推理结果。
pub trait Attestation {
    /// 校验签发根、吊销、时效、节点和租户。身份不能证明模型执行。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn node(
        &self,
        subject: Subject,
        proof: Envelope,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
    /// 验短期凭据与任务、节点、租户、代次及制品摘要绑定，拒绝过期重放。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn workload(
        &self,
        owner: Assignment,
        artifact: ArtifactDigest,
        proof: Envelope,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
    /// 固定规范化版本和信任根，校验完整覆盖、有效期与轮换状态。密钥或载荷错配拒绝。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn signature(
        &self,
        proof: Envelope,
        expected: ArtifactDigest,
        domain: String,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
    /// 核对可信设备、原始挑战、工作负载、时效和获批度量。消费挑战须原子。缺设备不能返回已验证。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn attest(
        &self,
        challenge: Challenge,
        response: Envelope,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
    /// 先验证受信清单，再比对实际字节摘要。不能以内容相同推导推理正确。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn artifact(
        &self,
        expected: ArtifactDigest,
        actual: ArtifactDigest,
        manifest: Envelope,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
}

/// 保留外部锚点，验证者与改写权限隔离。
pub trait EvidenceLog {
    /// 逐项验签、核来源和计量算法版本、重算历史报价、关联原冻结和完整借贷。缺项、混租户、估算冒充实测、错序或末尾截断拒绝。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn verify_chain(
        &self,
        items: Vec<ChainItem>,
        anchor: Anchor,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
    /// 复核当前角色、会话、对象和账户，默认拒绝，拒绝和允许均记录。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn authorize(
        &self,
        access: Access,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
    /// 仅授权密钥托管引用可轮换，核对旧引用后原子切换并审计。同一授权同目标重试返回原版本，同授权异目标拒绝。禁止返回密钥值或将敏感内容写日志。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn rotate(
        &self,
        access: Access,
        old_ref: String,
        new_ref: String,
    ) -> impl core::future::Future<Output = Result<u64, EvidenceError>> + Send;
    /// 核验唯一事件号和前序摘要，追加失败显式报错，相同重放返回同一摘要。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn append(
        &self,
        entry: AuditEntry,
    ) -> impl core::future::Future<Output = Result<ArtifactDigest, EvidenceError>> + Send;
    /// 校验签名、外部锚点、顺序、记录数和末尾摘要，禁止只验证剩余前缀。
    ///
    /// # Errors
    /// 违反上述条件返回 `EvidenceError`，无法确认结果时不得当作成功。
    fn verify_audit(
        &self,
        records: Vec<AuditEntry>,
        anchor: Anchor,
    ) -> impl core::future::Future<Output = Result<Verdict, EvidenceError>> + Send;
}
