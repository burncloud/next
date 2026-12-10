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

/// 显式结算时看到的价格。缺失价格（`Missing`）或单价为 0（`Zero`）均不得结算；对 `UsageUnreadable` 传入 0 金额的 `Priced` 亦按 `ZeroPrice` 拒绝，对已确认实际费用恰好为 0 的 `SettleUnfinished` 允许以相同的 `Priced(0)` 完成补结。金额是 `Money` 的整数最小单位，不用浮点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReconcileQuote {
    /// 缺少有效价格，拒绝结算。
    Missing,
    /// 单价为 0，拒绝结算。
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
