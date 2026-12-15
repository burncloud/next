use kernel::model::{ArtifactDigest, LeaseEpoch, Period, UnixMillis};

/// 下游健康分项，不合并成单一进程状态。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Dependency {
    /// 存储。
    Database,
    /// 认证。
    Identity,
    /// 钱包。
    Billing,
    /// 价格。
    Prices,
    /// 模型目录及上架可见性。
    Catalog,
    /// 管理入口的受控业务探测。
    Management,
    /// 上游。
    Upstream,
    /// 执行服务。
    Worker,
}

/// 探活结果。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Condition {
    /// 业务就绪。
    Ready,
    /// 局部失败。
    Degraded,
    /// 不可用。
    Down,
    /// 无新鲜信号。
    Unknown,
}

/// 进程存活不能替代业务就绪。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Status {
    /// 服务标识，不能仅靠依赖类别区分服务。
    pub service: String,
    /// 存活。
    pub alive: bool,
    /// 组件。
    pub component: Dependency,
    /// 状态。
    pub condition: Condition,
    /// 时间。
    pub at: UnixMillis,
    /// 有效租约代次。
    pub epoch: Option<LeaseEpoch>,
}

impl Status {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        service: String,
        alive: bool,
        component: Dependency,
        condition: Condition,
        at: UnixMillis,
        epoch: Option<LeaseEpoch>,
    ) -> Self {
        Self {
            service,
            alive,
            component,
            condition,
            at,
            epoch,
        }
    }
}

/// 按固定服务及时间窗口汇总。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Performance {
    /// 服务。
    pub service: String,
    /// 时间范围。
    pub window: Period,
    /// 实际采样时长，使用单调时钟，毫秒。
    pub elapsed_ms: u64,
    /// 同时在途的请求峰值。
    pub concurrency: u64,
    /// 已结束请求数，等于成功数加失败数。
    pub requests: u64,
    /// 正常完成的请求数。
    pub successes: u64,
    /// 失败数。
    pub errors: u64,
    /// 延时高分位。
    pub latency_p95_ms: Option<u64>,
    /// 有效首字时延中位数，毫秒。
    pub ttft_p50_ms: Option<u64>,
    /// 每秒有效输出 Token 数的千分单位，按总量和实际正时长计算。
    pub output_milli_tokens_per_second: Option<u64>,
    /// 消耗的进程 CPU 时间，毫秒。
    pub cpu_ms: Option<u64>,
    /// 进程驻留内存峰值，字节。
    pub rss_peak_bytes: Option<u64>,
    /// 数据库连接峰值。
    pub database_connections_peak: Option<u64>,
    /// 逐币种核算的账面余额减实测余额。未完成对账返回空选项，禁止合并币种或账户来抵消差额。
    pub discrepancies: Option<Vec<BalanceGap>>,
    /// 窗口结束时的后台任务。
    pub active: u64,
    /// 窗口结束时的未决总数，含待查量、待补结和待释放。未知时不填。
    pub pending: Option<u64>,
    /// 同一时刻已确认应扣但尚未结算的请求数。未知时不填，不能以未决总数代替。
    pub pending_settlement: Option<u64>,
    /// 样本保留至。
    pub retained_until: UnixMillis,
}

impl Performance {
    /// 按参数原值构造记录。
    /// `scope` 依次为 `service`、`window`、`elapsed_ms`。
    /// `traffic` 依次为 `concurrency`、`requests`、`successes`、`errors`。
    /// `timing` 依次为 `latency_p95_ms`、`ttft_p50_ms`、`output_milli_tokens_per_second`。
    /// `resources` 依次为 `cpu_ms`、`rss_peak_bytes`、`database_connections_peak`。
    /// `backlog` 依次为 `discrepancies`、`active`、`pending`、`pending_settlement`。
    #[must_use]
    pub fn new(
        scope: (String, Period, u64),
        traffic: (u64, u64, u64, u64),
        timing: (Option<u64>, Option<u64>, Option<u64>),
        resources: (Option<u64>, Option<u64>, Option<u64>),
        backlog: (Option<Vec<BalanceGap>>, u64, Option<u64>, Option<u64>),
        retained_until: UnixMillis,
    ) -> Self {
        let (service, window, elapsed_ms) = scope;
        let (concurrency, requests, successes, errors) = traffic;
        let (latency_p95_ms, ttft_p50_ms, output_milli_tokens_per_second) = timing;
        let (cpu_ms, rss_peak_bytes, database_connections_peak) = resources;
        let (discrepancies, active, pending, pending_settlement) = backlog;
        Self {
            service,
            window,
            elapsed_ms,
            concurrency,
            requests,
            successes,
            errors,
            latency_p95_ms,
            ttft_p50_ms,
            output_milli_tokens_per_second,
            cpu_ms,
            rss_peak_bytes,
            database_connections_peak,
            discrepancies,
            active,
            pending,
            pending_settlement,
            retained_until,
        }
    }
}

/// 在实施时复核审批与授权，拒绝复用到其他目标或版本。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Change {
    /// 幂等号。
    pub operation: String,
    /// 经办身份。
    pub actor: String,
    /// 服务或隔离目标。
    pub target: String,
    /// 变更前状态。
    pub expected: ArtifactDigest,
    /// 变更后目标。
    pub proposed: ArtifactDigest,
    /// 绑定操作、范围、版本与期限的审批编号。
    pub approval: String,
}

impl Change {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        operation: String,
        actor: String,
        target: String,
        expected: ArtifactDigest,
        proposed: ArtifactDigest,
        approval: String,
    ) -> Self {
        Self {
            operation,
            actor,
            target,
            expected,
            proposed,
            approval,
        }
    }
}

/// 重启受限于当前意图和写租约。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Restart {
    /// 服务。
    pub service: String,
    /// 预期代次。
    pub epoch: LeaseEpoch,
    /// 已尝试次数。
    pub attempt: u32,
    /// 退避截止。
    pub not_before: UnixMillis,
    /// 已批准恢复策略。
    pub policy: String,
    /// 故障单号。
    pub incident: String,
}

impl Restart {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        service: String,
        epoch: LeaseEpoch,
        attempt: u32,
        not_before: UnixMillis,
        policy: String,
        incident: String,
    ) -> Self {
        Self {
            service,
            epoch,
            attempt,
            not_before,
            policy,
            incident,
        }
    }
}

/// 备份回执不包含解密密钥。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Backup {
    /// 加密快照摘要。
    pub snapshot: ArtifactDigest,
    /// 一致恢复点。
    pub point: UnixMillis,
    /// 受管密钥引用。
    pub key_ref: String,
    /// 数据版本。
    pub schema: String,
    /// 留存截止。
    pub retention_end: UnixMillis,
}

impl Backup {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        snapshot: ArtifactDigest,
        point: UnixMillis,
        key_ref: String,
        schema: String,
        retention_end: UnixMillis,
    ) -> Self {
        Self {
            snapshot,
            point,
            key_ref,
            schema,
            retention_end,
        }
    }
}

/// 进行中的操作必须保留接管依据。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChangeState {
    /// 已应用的审计号。
    Applied(String),
    /// 待复核的操作号。
    Pending(String),
    /// 已安全回退的记录号。
    RolledBack(String),
}

/// 受理与送达分开。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AlertState {
    /// 已创建。
    Open,
    /// 已送达。
    Delivered,
    /// 责任人确认。
    Acknowledged(String),
    /// 已核验解决。
    Resolved(String),
}

/// 变更只附加记录。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct OpsAudit {
    /// 原始审批与快照。
    pub change: Change,
    /// 执行时刻。
    pub at: UnixMillis,
    /// 结果。
    pub result: ChangeState,
    /// 实际变更后摘要。
    pub observed: ArtifactDigest,
}

impl OpsAudit {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        change: Change,
        at: UnixMillis,
        result: ChangeState,
        observed: ArtifactDigest,
    ) -> Self {
        Self {
            change,
            at,
            result,
            observed,
        }
    }
}

/// 对账按账户及币种分别记录，重复键或缺少应核账户不能报告完整对账。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BalanceGap {
    /// 核算账户。
    pub account: kernel::model::AccountId,
    /// 带符号差额，单位为十亿分之一主货币。
    pub difference: kernel::model::SignedMoney,
}

impl BalanceGap {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(account: kernel::model::AccountId, difference: kernel::model::SignedMoney) -> Self {
        Self {
            account,
            difference,
        }
    }
}
