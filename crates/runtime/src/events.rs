use billing::model::HoldId;
use kernel::model::{AccountId, ChannelId, KeyId, Money, RequestId, UnixMillis};

/// 对已登记候选渠道的失败通知。只需关联信息的观察方可借用 [`ChannelFailed`] 的字段。
pub use kernel::events::ChannelAttemptFailed;

/// 上游正常结束但无法读出用量时的告警事件。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsageUnreadable {
    /// 请求标识。
    pub request: RequestId,
    /// 账户标识。
    pub account: AccountId,
    /// 密钥标识。
    pub key: KeyId,
    /// 保持挂起的冻结金额。
    pub held: Money,
    /// 事件发生时刻。
    pub at: UnixMillis,
}

/// `Overflow` 表示计价溢出，实际额超出 `u64`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActualCost {
    /// 算出的实际金额。
    Priced(Money),
    /// 计价算术溢出，无法表示为 `u64` 最小单位。
    Overflow,
}

/// 无法按实际金额结算而按冻结额封顶结算时的告警事件。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SettlementCapped {
    /// 请求标识。
    pub request: RequestId,
    /// 账户标识。
    pub account: AccountId,
    /// 密钥标识。
    pub key: KeyId,
    /// 本次封顶结算使用的冻结金额。
    pub held: Money,
    /// 原始实际费用或溢出标记。
    pub actual: ActualCost,
    /// 事件发生时刻。
    pub at: UnixMillis,
}

/// 实际费用比冻结额多出的部分。`Minor` 是同一币种多出的 `u64` 最小单位，`Overflow` 是计价溢出，`CurrencyMismatch` 是币种不同。不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shortfall {
    /// 同币种下实际费用高出冻结额的最小单位差额。
    Minor(u64),
    /// 计价发生算术溢出。
    Overflow,
    /// 实际费用与冻结额币种不一致。
    CurrencyMismatch,
}

/// 编排失败发生在哪一步。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    /// 密钥鉴权阶段。
    Authenticate,
    /// 密钥限额读取阶段。
    Limit,
    /// 限流准入判定阶段。
    Admit,
    /// 价格快照读取与校验阶段。
    Prices,
    /// 钱包冻结阶段。
    Hold,
    /// 上游渠道调用阶段。
    Upstream,
    /// 钱包结算阶段。
    Settle,
    /// 钱包释放阶段。
    Release,
}

/// `detail` 是底层错误的 `Debug` 输出，不含客户 key 和请求内容。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fault {
    /// 发生内部失败的编排阶段。
    pub stage: Stage,
    /// 可选的请求标识（在生成请求号前失败时为 `None`）。
    pub request: Option<RequestId>,
    /// 可选的账户标识（在鉴权成功前失败时为 `None`）。
    pub account: Option<AccountId>,
    /// 本阶段已执行的尝试次数。
    pub attempts: u32,
    /// 底层错误诊断摘要（不含客户密钥与请求内容）。
    pub detail: String,
}

/// meter 已在 `feed` 中报错、上游未正常结束，且未走客户端断开估算回退结算。此时释放冻结、不扣费。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MeterFailed {
    /// 请求标识。
    pub request: RequestId,
    /// 账户标识。
    pub account: AccountId,
    /// 密钥标识。
    pub key: KeyId,
    /// 被释放的冻结金额。
    pub held: Money,
    /// 事件发生时刻。
    pub at: UnixMillis,
}

/// 已决请求中读不出用量的比例从低于阈值升到达到阈值。分子和分母都是整数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UsageUnreadableRatio {
    /// 窗口内已决请求总数。
    pub decided: u64,
    /// 窗口内读不出用量的请求数。
    pub unreadable: u64,
    /// 统计窗口容量。
    pub window: u64,
    /// 告警比例分子。
    pub ratio_num: u64,
    /// 告警比例分母。
    pub ratio_den: u64,
    /// 事件发生时刻。
    pub at: UnixMillis,
}

/// 渠道在响应头发给客户端之前失败的原因。`ConnectFailed` 是连接失败、没有收到响应头；`TimedOut` 是超时、没有收到响应头；`ServerError` 是响应头为 5xx；`RateLimited` 是响应头为 429。客户端 4xx 不换渠道，不在这里。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelFailure {
    /// 上游连接失败，未收到响应头。
    ConnectFailed,
    /// 上游超时，未收到响应头。
    TimedOut,
    /// 上游返回 5xx 服务端错误响应头。
    ServerError,
    /// 上游返回 429 限流响应头。
    RateLimited,
}

/// 一个已登记的候选渠道失败，原因见 `ChannelFailure`。每个失败的已登记候选都发一次，包括最后一个（末位返回 5xx 或 429 时仍发本事件）；之后还有下一个候选就换渠道，候选耗尽后按 `Gateway::handle` 的终止规则释放冻结并返回（只要有候选返回过 5xx 或 429 就把最近一次该响应作为 `Reply` 返回，全部都在响应头之前失败才返回 `Self::Error`）。失败的尝试不计费。未登记的渠道不在此列，不得发本事件，按内部失败处理（发 `Fault`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChannelFailed {
    /// 请求标识。
    pub request: RequestId,
    /// 失败的候选渠道标识。
    pub channel: ChannelId,
    /// 渠道失败分类。
    pub failure: ChannelFailure,
    /// 事件发生时刻。
    pub at: UnixMillis,
}

/// 创建超过 24 小时且已确认读不到用量（仅限 `Suspended::UsageUnreadable`）的未结束冻结，由定时扫描器成功释放后发出的告警事件。若该冻结已被并发结算或释放，不得发出本事件。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HoldExpiredReleased {
    /// 被释放的冻结归属令牌。
    pub hold: HoldId,
    /// 请求标识。
    pub request: RequestId,
    /// 账户标识。
    pub account: AccountId,
    /// 密钥标识。
    pub key: KeyId,
    /// 释放的冻结金额。
    pub held: Money,
    /// 冻结创建时刻。
    pub created_at: UnixMillis,
    /// 自动释放时刻。
    pub released_at: UnixMillis,
}
