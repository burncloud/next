use crate::errors::LinkError;
use crate::model::{Affinity, Link, LinkSample, Peer, Session, TaskState};
use kernel::model::{AccountId, ArtifactDigest, Assignment, NodeId, RequestId, UnixMillis};

/// 仅限经过授权的对端和区域。不得以连接成功代替身份与加密校验。
pub trait Connections {
    /// 限定受信注册表和有效期，旧声明、重放或无权对端不得返回。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn discover(
        &self,
        account: AccountId,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Vec<Peer>, LinkError>> + Send;
    /// 核实两端租户、有效身份、新鲜挑战及吊销状态，完成端到端加密后才交付会话。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn authenticate(
        &self,
        link: Link,
        challenge: Vec<u8>,
    ) -> impl core::future::Future<Output = Result<Session, LinkError>> + Send;
    /// 先验证策略再尝试直连。按批准候选处理双栈和 NAT，限制总时长和次数。仅允许指定且获批中继，禁止静默降级。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn connect(
        &self,
        link: Link,
        attempts: u32,
        relay: Option<NodeId>,
    ) -> impl core::future::Future<Output = Result<Session, LinkError>> + Send;
    /// 复核双方身份、租户和区域，密钥轮换后旧会话失效。吊销、过期均不能续租。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn renew(
        &self,
        session: Session,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Session, LinkError>> + Send;
    /// 限量测量时延与双向有效吞吐。超过预算、中断或无新鲜样本均不可返回有效零延迟。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn measure(
        &self,
        session: Session,
        byte_budget: u64,
        until: UnixMillis,
    ) -> impl core::future::Future<Output = Result<LinkSample, LinkError>> + Send;
    /// 只评估相同制品摘要和允许的站点。无批准返回关闭，不改变路由或启动传输。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn affinity(
        &self,
        link: Link,
        digest: ArtifactDigest,
        approval: Option<String>,
    ) -> impl core::future::Future<Output = Result<Affinity, LinkError>> + Send;
}

/// 通过可信任务账本判定唯一持有者，重连不产生新业务标识。
pub trait Execution {
    /// 验证请求归属、目标节点和有效期。旧任务结果不明时不得重派，代次只增不减。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn claim(
        &self,
        session: Session,
        owner: Assignment,
        request: RequestId,
        until: UnixMillis,
    ) -> impl core::future::Future<Output = Result<TaskState, LinkError>> + Send;
    /// 按心跳与租约判断失联。确认未知结果后先查原尝试，不把失联视为未执行。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn observe(
        &self,
        owner: Assignment,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<TaskState, LinkError>> + Send;
    /// 提交时复核当前认证会话、账户及执行节点与持有者一致，并核验租期与当前代次。同结果重放只读原终态，不同结果拒绝。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn complete(
        &self,
        session: Session,
        owner: Assignment,
        result: ArtifactDigest,
    ) -> impl core::future::Future<Output = Result<TaskState, LinkError>> + Send;
    /// 先核验原执行凭证，已提交返回同一摘要，只有可证未执行才允许另行申请接管。
    ///
    /// # Errors
    /// 违反上述条件返回 `LinkError`，无法确认结果时不得当作成功。
    fn recover(
        &self,
        owner: Assignment,
        proof: String,
    ) -> impl core::future::Future<Output = Result<TaskState, LinkError>> + Send;
}
