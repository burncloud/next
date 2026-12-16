use billing::model::{PendingHold, PricingBasis};
use kernel::model::Money;

/// 网关返回给客户端的响应状态、流式标记与响应体流。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reply<B> {
    /// HTTP 状态码。
    pub status: u16,
    /// 是否为流式响应。
    pub streaming: bool,
    /// 转发给客户端的响应体字节流。
    pub body: B,
}

/// 显式结算时看到的价格。缺失价格（`Missing`）或有效单价为 0（`Zero`）均不得结算；对 `UsageUnreadable` 传入 0 金额的 `Priced` 亦按 `ZeroPrice` 拒绝，对已确认实际费用恰好为 0 的 `SettleUnfinished` 允许以相同的 `Priced(0)` 完成补结。金额是 `Money` 的整数最小单位，不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReconcileQuote {
    /// 缺少有效价格，拒绝结算。
    Missing,
    /// 有效单价为 0，拒绝结算。缓存原始价为 0 时先按普通输入价处理。
    Zero,
    /// 已确定的结算金额。
    Priced(Money),
}

/// 一笔留给对账的冻结，带着 `Wallet::hold` 返回的 `HoldId`。不是过期，列出时不结算、不释放。`UsageUnreadable` 保持挂起，直到显式结算或释放。`SettleUnfinished` 的 `amount` 是当时要交给 `Wallet::settle` 的金额，这里不重算、不改写。`UsageUnreadable` 和 `SettleUnfinished` 的 `basis` 是网关挂起当时已经选定的实际渠道的计价依据，显式结算时原样交给 `Wallet::settle`，不重算、不改写；`ReleaseUnfinished` 不扣费，没有 `basis`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Suspended {
    /// 上游正常结束但读不出用量，保持挂起等待查量或超期释放。
    UsageUnreadable {
        /// 挂起的未结束冻结记录。
        pending: PendingHold,
        /// 实际渠道的计价依据。
        basis: PricingBasis,
    },
    /// 金额已确认但结算尚未完成，等待补结。
    SettleUnfinished {
        /// 挂起的未结束冻结记录。
        pending: PendingHold,
        /// 已确认待补结的金额。
        amount: Money,
        /// 实际渠道的计价依据。
        basis: PricingBasis,
    },
    /// 释放尚未完成，等待重试释放。
    ReleaseUnfinished(PendingHold),
}

use kernel::model::{AccountId, LeaseEpoch, RequestId, UnixMillis};

/// 关闭后不可新建冻结。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionState {
    /// 接受新请求。
    Open,
    /// 只处理已准入任务。
    Draining,
    /// 停止写入。
    Stopped,
}

/// 同一时点的网关状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskCounts {
    /// 未完成后台任务。
    pub active: u64,
    /// 正在准入或补偿。
    pub admitting: u64,
    /// 当前准入状态。
    pub state: AdmissionState,
}

/// 当前实例写入资格，每次写入必须复核。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writer {
    /// 实例标识。
    pub instance: String,
    /// 单调代次。
    pub epoch: LeaseEpoch,
    /// 截止时间。
    pub expires: UnixMillis,
}

/// 有界排空结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainResult {
    /// 仍在途的任务。
    pub remaining: TaskCounts,
    /// 已落库待处理。
    pub pending: u64,
    /// 未交接，非零禁止宣称安全退出。
    pub unpersisted: u64,
}

/// 定位最后一个可靠切点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryStage {
    /// 已冻结。
    Reserved,
    /// 请求已发出。
    Sent,
    /// 收到成功响应头。
    Accepted,
    /// 取得计量。
    Metered,
    /// 待处理提交。
    Recorded,
    /// 结算中。
    Settling,
    /// 释放中。
    Releasing,
    /// 停机排空中。
    Draining,
}

/// 原冻结只能沿一个方向进入终态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryEvidence {
    /// 尚未调用。
    NotSent(PendingHold),
    /// 已调用但结果未知。
    Unverified(PendingHold),
    /// 用量已落库。
    Reading(billing::model::UsageRecord),
    /// 待核、待补结或待释放。
    Pending(Suspended),
}

/// 发送前已持久化的候选，尚不能作为成功响应或收费证明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptRef {
    /// 每次尝试唯一，不同于客户幂等号。
    pub trace: String,
    /// 原始渠道、官网模型、价格版本和请求时刻。
    pub candidate: PricingBasis,
    /// 实际发送的模型名。
    pub upstream: kernel::model::ModelId,
}

/// 不可更改原请求。已发送必须提供对应候选，只有已接受的响应可将其确认为计价依据。
/// 写入方拒绝阶段倒退、证据降级、错配令牌及已确认费用转释放。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handoff {
    /// 中断点。
    pub stage: RecoveryStage,
    /// 发送前可以没有候选，发送后必须校验对应尝试及原报价。
    pub attempt: Option<AttemptRef>,
    /// 已提交依据。
    pub evidence: RecoveryEvidence,
}

/// 资金终态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terminal {
    /// 已扣费。
    Settled(Money),
    /// 已释放。
    Released,
    /// 仍待核实或补偿。
    Pending,
}

/// 必须在记录之前去除凭据和请求正文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// 事件幂等标识。
    pub id: String,
    /// 所属账户。
    pub account: AccountId,
    /// 请求。
    pub request: RequestId,
    /// 发生阶段。
    pub stage: RecoveryStage,
    /// 固定错误码。
    pub code: String,
    /// 时间。
    pub at: UnixMillis,
}

/// 在进入资金冻结前取得的准入登记。持有登记期间停机计数不得归零。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionTicket {
    /// 已鉴权账户和原密钥号。
    pub principal: identity::model::Principal,
    /// 同账户唯一请求号。
    pub request: RequestId,
    /// 所属实例的有效写入代次。
    pub epoch: LeaseEpoch,
}

/// 准入登记的唯一交接方向。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionExit {
    /// 仅限已核实未冻结，禁止补偿释放。提交结果未知须保留准入计数并按账户及原请求核查，不能使用本分支。
    NoHold,
    /// 同一冻结已归属后台任务，排空继续追踪。
    Tracked(PendingHold),
    /// 已冻结但未入队，必须完成补偿或持久化接管。
    Compensate(PendingHold),
}

/// 在受管实例内唯一的迁移标识与已审核内容摘要。顺序以版本号为准。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Migration {
    /// 同一模块严格递增的版本号。
    pub version: u64,
    /// 与成功登记时相同的内容摘要。
    pub digest: kernel::model::ArtifactDigest,
}

/// 同一个业务库的所有者与有序记录。仅包含逻辑名称，不包含连接信息。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Schema {
    /// 数据库逻辑名。
    pub database: String,
    /// 迁移所属模块。
    pub component: String,
    /// 按实际执行顺序保存的迁移。
    pub history: Vec<Migration>,
}

/// 提交后读取的完整版本清单和本次成功应用的增量。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Installation {
    /// 与目标逐项相等的实际状态。
    pub current: Vec<Schema>,
    /// 只包含本次有变化的模块及新增迁移，不含之前已执行的版本。
    pub applied: Vec<Schema>,
}
