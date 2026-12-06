use billing::model::HoldId;
use kernel::model::{AccountId, ChannelId, KeyId, Money, RequestId, UnixMillis};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsageUnreadable {
    pub request: RequestId,
    pub account: AccountId,
    pub key: KeyId,
    pub held: Money,
    pub at: UnixMillis,
}

/// `Overflow` 表示计价溢出，实际额超出 `u64`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActualCost {
    Priced(Money),
    Overflow,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SettlementCapped {
    pub request: RequestId,
    pub account: AccountId,
    pub key: KeyId,
    pub held: Money,
    pub actual: ActualCost,
    pub at: UnixMillis,
}

/// 实际费用比冻结额多出的部分。`Minor` 是同一币种多出的 `u64` 最小单位，`Overflow` 是计价溢出，`CurrencyMismatch` 是币种不同。不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shortfall {
    Minor(u64),
    Overflow,
    CurrencyMismatch,
}

/// 编排失败发生在哪一步。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    Authenticate,
    Limit,
    Admit,
    Prices,
    Hold,
    Upstream,
    Settle,
    Release,
}

/// `detail` 是底层错误的 `Debug` 输出，不含客户 key 和请求内容。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fault {
    pub stage: Stage,
    pub request: Option<RequestId>,
    pub account: Option<AccountId>,
    pub attempts: u32,
    pub detail: String,
}

/// meter 已在 `feed` 中报错、上游未正常结束，且未走客户端断开估算回退结算。此时释放冻结、不扣费。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MeterFailed {
    pub request: RequestId,
    pub account: AccountId,
    pub key: KeyId,
    pub held: Money,
    pub at: UnixMillis,
}

/// 已决请求中读不出用量的比例从低于阈值升到达到阈值。分子和分母都是整数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UsageUnreadableRatio {
    pub decided: u64,
    pub unreadable: u64,
    pub window: u64,
    pub ratio_num: u64,
    pub ratio_den: u64,
    pub at: UnixMillis,
}

/// 渠道在响应头发给客户端之前失败的原因。`ConnectFailed` 是连接失败、没有收到响应头；`TimedOut` 是超时、没有收到响应头；`ServerError` 是响应头为 5xx；`RateLimited` 是响应头为 429。客户端 4xx 不换渠道，不在这里。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelFailure {
    ConnectFailed,
    TimedOut,
    ServerError,
    RateLimited,
}

/// 一个已登记的候选渠道失败，原因见 `ChannelFailure`。每个失败的已登记候选都发一次，包括最后一个（末位返回 5xx 或 429 时仍发本事件）；之后还有下一个候选就换渠道，候选耗尽后按 `Gateway::handle` 的终止规则释放冻结并返回（只要有候选返回过 5xx 或 429 就把最近一次该响应作为 `Reply` 返回，全部都在响应头之前失败才返回 `Self::Error`）。失败的尝试不计费。未登记的渠道不在此列，不得发本事件，按内部失败处理（发 `Fault`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChannelFailed {
    pub request: RequestId,
    pub channel: ChannelId,
    pub failure: ChannelFailure,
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
