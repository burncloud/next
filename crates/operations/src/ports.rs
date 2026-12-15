use crate::errors::OpsError;
use crate::model::{
    AlertState, Backup, Change, ChangeState, Dependency, OpsAudit, Performance, Restart, Status,
};
use kernel::model::{AccountId, ArtifactDigest, Period, RequestId, UnixMillis};

/// 实例由可信会话构造，每次重新验证当前身份、权限及可访问的账户和资源。告警确认者取自此会话。只返回脱敏结果。
pub trait Observe {
    /// 分离存活、就绪和失联，按组件独立判断。旧心跳不得覆盖新故障。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn status(
        &self,
        service: String,
        dependency: Dependency,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Status, OpsError>> + Send;
    /// 限具备该服务及相应账户读取权限的受信采集方。核对样本范围、单位和保留期。
    /// 计算时检查计数守恒及溢出。相同采样点已知待补结数不能大于已知未决总数。缺样本返回空选项，未批准门槛时不作达标判定。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn metrics(
        &self,
        service: String,
        period: Period,
    ) -> impl core::future::Future<Output = Result<Performance, OpsError>> + Send;
    /// 同事件去重，送达失败保留重试。只有责任人能确认，未核对恢复不得关闭。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn alert(
        &self,
        incident: String,
        component: Dependency,
        state: AlertState,
    ) -> impl core::future::Future<Output = Result<AlertState, OpsError>> + Send;
    /// 授权后按账户和请求串联脱敏阶段及证据编号，禁止输出凭据或正文。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn diagnose(
        &self,
        account: AccountId,
        request: RequestId,
    ) -> impl core::future::Future<Output = Result<Vec<String>, OpsError>> + Send;
}

/// 实例绑定可信会话，所有操作含审计读取均须逐次重新核权。生产资金、删除和安全变更必须保留人工审批，所有写操作先核原状态再核生效结果。
pub trait Operate {
    /// 先检查主动停机意图、上限、退避和旧租约失效，再接管原未决操作。不得重放推理或重复写账。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn restart(
        &self,
        intent: Restart,
    ) -> impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send;
    /// 签名覆盖制品、版本与批次。先验证数据兼容和受批范围，失败停止扩展。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn upgrade(
        &self,
        change: Change,
        signature: String,
        cohort: String,
    ) -> impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send;
    /// 只回退兼容的程序与配置，不得覆盖已提交账本。不可逆迁移需另行处理。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn rollback(
        &self,
        change: Change,
        previous: ArtifactDigest,
    ) -> impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send;
    /// 核验范围和权限，形成加密一致恢复点，留存和完整性校验失败必须告警。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn backup(
        &self,
        change: Change,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Backup, OpsError>> + Send;
    /// 只允许隔离恢复，按原始摘要和模式验证，再核对账户、冻结、账本、价格和未决。不得直接覆盖生产。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn restore(
        &self,
        change: Change,
        snapshot: Backup,
    ) -> impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send;
    /// 先验证合法性、凭据引用和版本，失败保持原配置，敏感变更须复核审批。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn configure(
        &self,
        change: Change,
        version: u64,
    ) -> impl core::future::Future<Output = Result<ChangeState, OpsError>> + Send;
    /// 授权后按原操作号返回不可改写的前后状态、经办者、批准依据和结果。
    ///
    /// # Errors
    /// 违反上述条件返回 `OpsError`，无法确认结果时不得当作成功。
    fn audit(
        &self,
        operation: String,
    ) -> impl core::future::Future<Output = Result<Vec<OpsAudit>, OpsError>> + Send;
}
