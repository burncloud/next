use core::time::Duration;

use billing::model::{ModelUsage, PendingHold};
use billing::ports::{Pricing, Quoted};
use kernel::model::{ChannelId, ModelId, RequestId, UnixMillis};
use router::ports::ByteStream;

use crate::errors::{ReconcileError, Rejection};
use crate::events::{
    ChannelFailed, Fault, HoldExpiredReleased, MeterFailed, SettlementCapped, Shortfall,
    UsageUnreadable, UsageUnreadableRatio,
};
use crate::model::{ReconcileQuote, Reply, Suspended};

/// 网关单次请求端到端编排入口端口。
pub trait Gateway {
    /// 编排失败或业务拒绝转换后的错误类型。
    type Error: From<Rejection>;
    /// 返回给客户端的响应体字节流类型。
    type Body: ByteStream;

    /// 按顺序执行：认证、限流、确定 `RequestId`、读请求时刻 `at`、读账户的 `CustomerType`、列出官网模型已上架的渠道并对每个渠道按同一个 `at` 取快照、由 `ChannelRanker` 排序、估算冻结额并冻结、按顺序对每个渠道先 `Adapter::rewrite_model`（改成该渠道 `ModelRoute::upstream_model`）再调用上游、边读边转发、结算。有 `idempotency_key` 时按账号用它，否则 `RequestIds::next_id` 生成，且每次都不能与之前重复。没有 `RequestsPerMinute` 时不限流。冻结额是各候选渠道快照对 `limit` 计价的最大值，结算用实际渠道自己的那份快照，并把 `PricingBasis` 交给 `Wallet::settle`。取不到价的渠道（价格缺失、普通输入或输出售价为 0、缓存售价高于普通输入售价、非 `USD`、单价超过 `i64::MAX` 等不可入账坏行）不参与，并发 `Fault`；一个渠道都不剩时拒绝，不冻结。`Wallet::hold` 成功时返回这一笔冻结的 `HoldId`。之后的 `settle` 和 `release` 必须带上它。`hold` 失败时没有 `HoldId`，不得调用 `release`。
    ///
    /// 缓存售价为 0 表示未单列缓存价，按普通输入价计算，原始来源保留。已经归一化的普通输入不能再次扣除缓存命中。
    ///
    /// `Admission::Throttled`，或同一 `RequestId` 已经冻结或结算过时，不再冻结、不再调用上游。
    ///
    /// 上游正常结束指 `ByteStream` 返回 `None` 且 `UsageMeter::ended` 为真。结局只有一个：
    /// - 读到上游实际用量：用这笔 `HoldId` 按实际金额 `Wallet::settle`，不再按冻结额封顶，允许可用余额进入小额负余额（USD 默认下限 `-$5.00`）；若超负余额下限返回 `OverdraftLimitExceeded`，冻结保持挂起并报 `Fault` 告警，待充值后由扫描器或人工补结。仅当计价本身溢出、金额超出账本可表示范围（超过 `i64::MAX`）或币种不一致无法算出可入账金额时，按冻结额封顶并发 `SettlementCapped` 与 `Shortfall`。上游没有正常结束但读到了用量，也这样结算。
    /// - 客户端已断开且读不到上游实际用量：若 `UsageMeter::generated_usage` 返回 `Some`（输入 token 加已生成输出 token），按该估算用量结算；尚未生成任何输出增量时，按下方正常结束或中断分支处理。
    /// - 上游正常结束但读不到用量（且未走断开估算结算）：不 `release`、不按 0 也不按冻结额结算，冻结挂起等对账与定时扫描，发 `UsageUnreadable`，照常返回响应体。这条进入 `Suspended::UsageUnreadable`，并带上实际渠道的 `PricingBasis`。
    /// - 已登记渠道在响应头之前失败（用 `Upstream::no_response` 归类为 `ChannelFailure::ConnectFailed` 或 `TimedOut`）、或响应头是 5xx、429：发 `ChannelFailed`；之后还有下一个候选就换渠道，换渠道期间冻结一直保留。候选全部耗尽时，最后一个失败的候选同样发 `ChannelFailed`，并用这笔 `HoldId` `release`：只要有候选返回过 5xx 或 429（无论是最后一个候选返回 5xx/429，还是前面候选返回 5xx/429、后续候选都在响应头之前失败），都把最近一次收到的 5xx 或 429 上游响应作为 `Reply` 返回，不当成编排失败；仅当全部候选都在响应头之前失败、从未收到上游响应头时，才作为 `Self::Error` 返回。第一个返回 2xx 响应头的渠道就是实际渠道。客户端 4xx 和其余非 2xx、非 5xx、非 429 的状态不换渠道，原样返回并 `release`。响应头发给客户端之后不再换渠道。未登记的渠道不得调用 `Upstream::no_response`，也不得发 `ChannelFailed`，按内部失败处理（发 `Fault`）。
    /// - 上游没有正常结束且没有用量（且未走断开估算结算）：用这笔 `HoldId` `release`，不扣费。2xx 且 meter 的 `feed` 已报错时，释放之外再发 `MeterFailed`。
    ///
    /// 调用方丢弃 `Reply::body`（客户端断开）时，读完上游的任务交给 `Spawn`，不能因丢弃而取消，按上面的结局处理。结算或释放没有完成时，冻结留给对账：结算没有完成进入 `Suspended::SettleUnfinished`（同样带 `PricingBasis`），释放没有完成进入 `Suspended::ReleaseUnfinished`。显式动作只走 `Reconciliation`，并且必须交回原来的 `HoldId`。
    ///
    /// `Lifetime` 的 `since` 是 `UnixMillis(0)`。`Daily`、`Monthly` 的 `since` 按 `Clock::now` 所在的 UTC 自然日、自然月起点算。
    ///
    /// # Errors
    ///
    /// `ApiKeys::authenticate` 返回 `None` 时为 `Rejection::Unauthenticated`。`ApiKeys::limit` 返回 `None` 时为 `Rejection::UnknownKey`。`Admission::Throttled` 时为 `Rejection::RateLimited`。同一 `RequestId` 已经冻结或结算过时为 `Rejection::DuplicateRequest`。`Wallet::hold` 返回余额不足、超限或币种不一致时，分别为 `Rejection::InsufficientBalance`、`Rejection::LimitExceeded`、`Rejection::CurrencyMismatch`。这些拒绝由 `Rejection` 转换成 `Self::Error`。
    ///
    /// `Adapter::prepare` 失败、没有价格、普通输入或输出售价为 0、所有候选渠道都在响应头之前失败，以及其余 `BillingRejection`（如 `Overflow`、`HoldNotFound`、`HoldMismatch`）和 `WalletError::Storage`，作为 `Self::Error` 返回，不映射成 `Rejection`。还没调用上游、且 `hold` 已经返回 `HoldId` 时，用这个令牌 `release`。没有令牌时什么都不释放。
    fn handle(
        &self,
        key: &str,
        idempotency_key: Option<&str>,
        body: &[u8],
    ) -> impl core::future::Future<Output = Result<Reply<Self::Body>, Self::Error>> + Send;
}

/// 客户端断开后仍要跑完的任务交给它。
pub trait Spawn: Send + Sync + 'static {
    /// 任务必须跑到结束，不能因为调用方丢弃 `Reply::body` 而取消。
    fn spawn<F>(&self, task: F)
    where
        F: core::future::Future<Output = ()> + Send + 'static;

    /// 结算或释放存储失败后，两次重试之间等待用。
    fn sleep(&self, duration: Duration) -> impl core::future::Future<Output = ()> + Send;
}

/// 每个请求先读一次请求时刻 `at`，再对每个候选渠道按同一个 `at` 各取一份快照。快照既能计价（`Pricing`），也能交出它背后的售价版本（`Quoted`），网关据此构造 `PricingBasis`。冻结取各份快照对冻结用量上限计价的最大值，结算只用实际渠道自己的那份。价格缺失或普通输入、输出任一售价为 0 的渠道不得参与，没有一个渠道能用时不得冻结。
pub trait PriceSource: Send + Sync + 'static {
    /// 支持计价并携带售价版本的价格快照类型。
    type Prices: Pricing<Usage = ModelUsage, Error: Send> + Quoted + Send + 'static;
    /// 读取或校验价格快照失败的错误类型。
    type Error: core::fmt::Debug + Send;

    /// `model` 是官网模型名。取 `at` 时刻已生效的售价版本，不读还没通过检查的候选价。
    ///
    /// # Errors
    ///
    /// 价格表读不出来，该渠道在 `at` 时刻没有价格，或有普通输入或输出售价为 0、缓存售价高于普通输入售价、非 `USD` 等坏行时返回 `Self::Error`，不能用部分价格表继续。仅缓存售价为 0 时按普通输入价计，保留原版本。
    fn snapshot(
        &self,
        channel: &ChannelId,
        model: &ModelId,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Self::Prices, Self::Error>> + Send;
}

/// 请求没带 `Idempotency-Key` 时生成 `RequestId`。
pub trait RequestIds: Send + Sync + 'static {
    /// 每次返回的值都不能与之前的重复。
    fn next_id(&self) -> RequestId;
}

/// 首期由实现方写结构化日志：`usage_unreadable`、`usage_unreadable_ratio`、`settlement_capped`、`meter_failed`、`channel_failed`、`hold_expired_released` 和 `fault`。本 crate 不写日志。
pub trait Report: Send + Sync + 'static {
    /// 上游正常结束但读不到用量。冻结挂起，不释放，不按 0 结算。
    fn usage_unreadable(&self, event: &UsageUnreadable);

    /// 已决请求中读不出用量的比例升到阈值。
    fn usage_unreadable_ratio(&self, event: &UsageUnreadableRatio);

    /// 计价溢出、算出金额超过账本 `i64::MAX` 上限（此时 `ActualCost::Priced(actual)` 且 `Shortfall::Minor(actual - held)`）或币种不一致导致无法按实际金额结算时，按冻结额封顶结算。
    fn settlement_capped(&self, event: &SettlementCapped, shortfall: Shortfall);

    /// 上游没有正常结束、meter 的 `feed` 已报错，且未走客户端断开估算回退结算时发出；此时释放冻结，不扣费。若客户端断开后 `UsageMeter::generated_usage` 返回有效估算并完成结算，则不发本事件。
    fn meter_failed(&self, event: &MeterFailed);

    /// 一个已登记的候选渠道失败：响应头之前连接失败或超时，或响应头是 5xx、429。每个失败的已登记候选都发一次，包括最后一个（末位返回 5xx 或 429 时仍发本事件）；之后还有下一个候选就换渠道，候选耗尽时按 `Gateway::handle` 的终止规则释放冻结并返回。未登记的渠道不发本事件，按内部失败处理（发 `Fault`）。
    fn channel_failed(&self, event: &ChannelFailed);

    /// 定时扫描器对创建超过 24 小时且已确认读不到用量（仅限 `Suspended::UsageUnreadable`，不包括仍在读上游的请求和已有金额的 `Suspended::SettleUnfinished`）的未结束冻结成功执行释放后发出告警；若并发结算或释放已先一步结束该冻结，不得发本事件。
    fn hold_expired_released(&self, event: &HoldExpiredReleased);

    /// 编排中的内部失败。
    fn fault(&self, fault: &Fault);
}

/// 列出挂起的冻结，并带着原来的 `HoldId` 显式结算或释放。
///
/// 本接口不接受时间上界，列出时不自动结算或释放。定时扫描器按每 10 分钟一轮、以 `pending.created_at` 为起算时刻执行，并严格按「先查用量、再判释放」顺序处理：
/// - 创建超过 1 小时：先检查该冻结是否已有 `Suspended::SettleUnfinished` 金额，或能从上游/持久化结算上下文读出实际用量；只要读得到用量（即使已超过 24 小时），不得按 24 小时超期释放：其中算出费用大于 0 的，通过 `Reconciliation::settle` 先完成合法性校验并原子转为 `Suspended::SettleUnfinished` 后补结；若已核实真实用量为 0（在原非零 `PricingBasis` 下算出费用为 0），则直接调用 `Reconciliation::release` 无扣费退回冻结且不触发 `HoldExpiredReleased` 告警；
/// - 创建超过 1 小时但不到 24 小时且仍读不到用量：保持挂起，不动钱；
/// - 创建超过 24 小时且先查用量后仍确认读不到用量（仅限 `Suspended::UsageUnreadable`）：原子执行释放并触发 `HoldExpiredReleased` 告警；
/// - `Suspended::SettleUnfinished` 即使超过 24 小时也不得自动释放，只持续告警等待充值或人工补结。账本只插入，不改已有行；只使用 `USD`。
pub trait Reconciliation: Send + Sync + 'static {
    /// 底层钱包或挂起名单存储失败的错误类型。
    type Error: Send;

    /// 返回仍挂起的冻结，按 `created_at`、账户、请求排序。没有则空列表。
    ///
    /// 只包括 `Suspended` 的三种。不包括仍在读取或转发的冻结，不包括上游失败或断开且没有用量时已经释放的冻结，也不包括客户端断开后已经按实际用量结算的冻结。每条 `pending.hold` 都是 `Wallet::hold` 返回的 `HoldId`。
    ///
    /// # Errors
    ///
    /// 读不到名单时返回 `ReconcileError::Wallet(WalletError::Storage)`。
    fn suspended(
        &self,
    ) -> impl core::future::Future<Output = Result<Vec<Suspended>, ReconcileError<Self::Error>>> + Send;

    /// 显式结算。必须把 `pending.hold` 原样交给 `Wallet::settle`，并带上同一条的账户和请求。不能只按账户和请求结算。`Wallet::settle` 的 `basis` 取名单里匹配到的那一条（`UsageUnreadable` 或 `SettleUnfinished`）自带的 `basis`，原样交出，不由调用方传入。
    ///
    /// `UsageUnreadable` 与 `SettleUnfinished` 在没有价格（`ReconcileQuote::Missing`）或有效单价为 0（`ReconcileQuote::Zero`，不含按普通输入价计费的缓存价占位值）时都拒绝，分别返回 `MissingPrice`、`ZeroPrice`，不按 0 结算，名单保留。对 `UsageUnreadable`，传入 `ReconcileQuote::Priced` 且金额为 0 仍返回 `ZeroPrice`（若已核实真实用量为 0 且费用为 0，按上方扫描器规则改走 `Reconciliation::release` 无扣费退回且不发 `HoldExpiredReleased`）；对已确认实际用量的 `SettleUnfinished`，`ReconcileQuote::Priced` 只能等于名单上记录的金额（若当时确认的实际费用恰好为 0 且落入 `SettleUnfinished`，允许按相同的 `Priced(0)` 完成补结，不死锁）。币种不是 `USD` 时返回 `BillingRejection::CurrencyMismatch`。允许提交大于冻结额的实际金额，由 `Wallet::settle` 按当前余额与负余额下限原子判定；对于原为 `UsageUnreadable` 的项，实现必须先校验金额币种为 `USD`、金额在账本 `i64::MAX` 范围内、且原 `PricingBasis` 单价均为 `USD` 且单价与 `at` 不超过 `i64::MAX`（任一不满足则直接返回对应错误、不改名单），校验通过后、调用 `Wallet::settle` 前先原子提交持久化状态转换，将其转为 `Suspended::SettleUnfinished { pending, amount, basis }`（保留已确认金额与原 `PricingBasis`，并与并发的 24 小时自动释放互斥竞争同一状态转换），防止进程崩溃、透支拒结或临时存储故障后被扫描器误释放丢失已确认费用。同 `Wallet::settle`，补结不因密钥 `KeyCap` 拒结，完整结算金额计入该密钥累计花费以限制其后续新冻结。`ReleaseUnfinished` 不能改成结算。
    ///
    /// # Errors
    ///
    /// 账户和请求不在名单里时返回 `ReconcileError::NotSuspended`。`HoldId` 不符时返回 `ReconcileError::Wallet(WalletError::Rejected(BillingRejection::HoldMismatch))`，不结算、不释放。`ReleaseUnfinished` 返回 `ReconcileError::WrongAction`。`SettleUnfinished` 的 `Priced` 与名单金额不同时返回 `ReconcileError::AmountChanged`。传入 `Missing` 或 `Zero` 时，`UsageUnreadable` 与 `SettleUnfinished` 都返回 `ReconcileError::MissingPrice`、`ReconcileError::ZeroPrice`；对 `UsageUnreadable` 传入 0 金额 `Priced` 同样返回 `ReconcileError::ZeroPrice`。非 `USD` 返回 `ReconcileError::Wallet(WalletError::Rejected(BillingRejection::CurrencyMismatch))`；`PricingBasis` 含非 `USD` 返回 `UnsupportedCurrency`，金额或 `PricingBasis` 字段超过 `i64::MAX` 返回 `Overflow`，这些前置永久错误在状态转换前拒绝、不改名单。前置校验通过并持久化为 `SettleUnfinished` 后，调用钱包遇到的超过负余额下限（`OverdraftLimitExceeded`）、`HoldNotFound` 或存储失败（`WalletError::Storage`）放在 `ReconcileError::Wallet` 返回。`AlreadySettled` 与 `AlreadyReleased` 表示这笔冻结在钱包里已经结束，该条不再挂起，之后不得再出现在 `suspended` 里。
    fn settle(
        &self,
        pending: &PendingHold,
        quote: ReconcileQuote,
    ) -> impl core::future::Future<Output = Result<(), ReconcileError<Self::Error>>> + Send;

    /// 显式释放，不扣费。必须把 `pending.hold` 原样交给 `Wallet::release`。
    ///
    /// `Suspended::ReleaseUnfinished` 和 `Suspended::UsageUnreadable` 可以释放。`Suspended::SettleUnfinished` 不能改成释放（即使超过 24 小时也只能持续告警并等待补结，不得自动释放）。定时扫描器仅在以下两种情形可对 `Suspended::UsageUnreadable` 调用释放：（1）创建超过 1 小时且已核实真实用量为 0（在原非零 `PricingBasis` 下算出费用为 0），无扣费退回冻结且不发 `HoldExpiredReleased`；（2）创建超过 24 小时且先查用量后仍确认读不到用量（并非仍在读取上游或已有金额待补结），释放成功后触发 `HoldExpiredReleased` 告警。两类路径均在状态转换与钱包层与并发 `settle` 通过 `HoldId` 原子互斥；若并发结算或释放已先完成（`AlreadySettled` / `AlreadyReleased`），则从挂起名单移除且不再触发 `HoldExpiredReleased`。上游未正常结束且实际用量与断开估算用量均缺失时，网关已经释放，那些冻结不经过本方法；若客户端断开但上游正常结束且两者皆缺失，冻结仍进入 `Suspended::UsageUnreadable`。
    ///
    /// # Errors
    ///
    /// 不在名单里时返回 `ReconcileError::NotSuspended`。`HoldId` 不符时返回 `ReconcileError::Wallet(WalletError::Rejected(BillingRejection::HoldMismatch))`，不释放。`SettleUnfinished` 返回 `ReconcileError::WrongAction`。`HoldNotFound` 和存储失败放在 `ReconcileError::Wallet`，名单不变。`AlreadyReleased` 与 `AlreadySettled` 表示这笔冻结在钱包里已经结束，该条不再挂起，之后不得再出现在 `suspended` 里。
    fn release(
        &self,
        pending: &PendingHold,
    ) -> impl core::future::Future<Output = Result<(), ReconcileError<Self::Error>>> + Send;
}

use crate::errors::LifecycleError;
use crate::model::{
    AdmissionExit, AdmissionTicket, Diagnostic, DrainResult, Handoff, TaskCounts, Terminal, Writer,
};

/// 数据库、鉴权、目录、计价、钱包和管理入口全部装配后才可就绪。
pub trait TaskControl {
    /// 仅存活或仅端口可用时不得判为业务就绪。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn ready(&self) -> impl core::future::Future<Output = Result<bool, LifecycleError>> + Send;
    /// 只读原任务集。断连不得取消必要结算，已冻结未入队的补偿也需追踪。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn counts(
        &self,
    ) -> impl core::future::Future<Output = Result<TaskCounts, LifecycleError>> + Send;
    /// 先停新冻结，再关闭接入。已获令牌而无法入队的请求用原令牌补偿，重复关闭幂等。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn close(
        &self,
        writer: Writer,
    ) -> impl core::future::Future<Output = Result<TaskCounts, LifecycleError>> + Send;
    /// 不得无限等待。超时保留未决，关键交接失败需异常退出。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn drain(
        &self,
        writer: Writer,
        deadline: UnixMillis,
    ) -> impl core::future::Future<Output = Result<DrainResult, LifecycleError>> + Send;
}

/// 同一租约内原子校验代次与资金操作，旧写入者不得继续。
pub trait Recovery {
    /// 独占写入，只有旧租约已失效才可接管，重复接管不得重复收费。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn take_over(
        &self,
        instance: String,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Writer, LifecycleError>> + Send;
    /// 发送和接收阶段须绑定唯一尝试及待核记录，计量后只接受真实读数或对应的待处理依据。排空保留原阶段证据。拒绝后退。交付终止帧前持久保存可验证计量。相同记录幂等，拒绝变更原冻结、尝试、金额和价格依据。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn persist(
        &self,
        writer: Writer,
        record: Handoff,
    ) -> impl core::future::Future<Output = Result<(), LifecycleError>> + Send;
    /// 只读取已提交记录，按账户和请求号关联尝试。未知结果禁止再次推理，不虚构报价。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn restore(
        &self,
        writer: Writer,
    ) -> impl core::future::Future<Output = Result<Vec<Handoff>, LifecycleError>> + Send;
    /// 仅对已核实费用，按原金额和原快照补结。失去租约或写入失败不得转释放。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn retry_charge(
        &self,
        writer: Writer,
        record: Handoff,
    ) -> impl core::future::Future<Output = Result<Terminal, LifecycleError>> + Send;
    /// 仅处理已核实可释放的原令牌，重复操作无第二次退款。拒绝释放已知费用。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn retry_release(
        &self,
        writer: Writer,
        record: Handoff,
    ) -> impl core::future::Future<Output = Result<Terminal, LifecycleError>> + Send;
    /// 每十分钟复查。超一小时核已知用量，超二十四小时仅按既定规则释放无用量项并告警。待核实与已知无用量分开。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn scan(
        &self,
        writer: Writer,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Vec<Handoff>, LifecycleError>> + Send;
}

/// 普通日志不能充当关键事件回执。
pub trait ReliableReport {
    /// 按请求关联阶段和结果，队列已满时显式报告丢弃。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn log(
        &self,
        event: Diagnostic,
    ) -> impl core::future::Future<Output = Result<(), LifecycleError>> + Send;
    /// 仅持久化成功后返回稳定回执。重放去重，封存、延迟写错及超时显式失败。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn commit(
        &self,
        event: Diagnostic,
        deadline: UnixMillis,
    ) -> impl core::future::Future<Output = Result<String, LifecycleError>> + Send;
    /// 触发可追踪告警。返回受理号不表示人员已确认。
    ///
    /// # Errors
    /// 违反上述条件返回 `LifecycleError`，无法确认结果时不得当作成功。
    fn alert(
        &self,
        event: Diagnostic,
    ) -> impl core::future::Future<Output = Result<String, LifecycleError>> + Send;
}

/// 新冻结与停机门禁共享原子准入点。登记不能代替账户鉴权和限额检查。
pub trait AdmissionControl {
    /// 仅接纳通过认证的原主体，按账户和请求标识排他登记。成功后计入在途。
    ///
    /// # Errors
    /// 门禁已关、租约无效、主体已失效或请求重复时拒绝，不得开始冻结。
    fn begin(
        &self,
        writer: Writer,
        principal: identity::model::Principal,
        request: RequestId,
    ) -> impl core::future::Future<Output = Result<AdmissionTicket, LifecycleError>> + Send;

    /// 同一登记只完成一次。转交任务或补偿完成后才移除准入计数。
    ///
    /// # Errors
    /// 代次、账户、请求、密钥或实际持有的令牌不一致时拒绝。交接失败不得提前清零。
    fn transfer(
        &self,
        ticket: AdmissionTicket,
        exit: AdmissionExit,
    ) -> impl core::future::Future<Output = Result<TaskCounts, LifecycleError>> + Send;
}

use crate::errors::InstallError;
use crate::model::{Installation, Schema};

/// 仅在本实例的受管组件内执行。目标清单来自批准的部署制品，不能由公网调用方指定。
pub trait Deployment {
    /// 只读检查全部受管模块，尚无业务表的已配置库返回空历史。不能把连接失败当作空库。
    ///
    /// # Errors
    /// 存储不可用、缺少受管库或无法确定历史时返回错误。
    fn inspect(
        &self,
    ) -> impl core::future::Future<Output = Result<Vec<Schema>, InstallError>> + Send;

    /// 排他核实每个库的历史均为目标前缀后再追加。每个迁移与其登记原子提交。
    /// 跨库失败保留已提交前缀，重启时先读回。相同目标再次执行返回空增量。
    /// 禁止重置业务数据、修改账本或自动降级。全部读回与目标一致后才允许进行业务就绪检查。
    ///
    /// # Errors
    /// 清单不完整、版本漂移、锁冲突或提交结果未确认均不得返回成功。
    fn migrate(
        &self,
        target: Vec<Schema>,
    ) -> impl core::future::Future<Output = Result<Installation, InstallError>> + Send;
}
