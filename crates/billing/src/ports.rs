use kernel::model::{
    AccountId, ChannelId, CreditId, Currency, KeyId, ModelId, Money, PlatformId, RequestId,
    SignedMoney, UnixMillis,
};

use crate::errors::{FundingError, PriceVersionError, WalletError};
use crate::model::{
    Credited, DiscountScope, DiscountVersion, Entry, HoldId, KeyCap, OfficialPriceVersion, Opened,
    PendingHold, PricingBasis, SellingPriceVersion,
};

/// 按用量计算应付金额的计价端口。
pub trait Pricing {
    /// 输入的用量类型。
    type Usage;
    /// 查价或计价失败的错误类型。
    type Error;

    /// # Errors
    ///
    /// 普通输入、命中和输出分别乘单价，合计仅向上取整一次。普通输入或输出单价为 0、
    /// 缓存价高于普通输入价、没配价格的模型或金额溢出时返回 `Self::Error`，不按 0 计价，不回退到其他模型的价格。仅缓存价为 0 时使用同模型本版本普通输入价。
    fn price(&self, usage: &Self::Usage) -> Result<Money, Self::Error>;
}

/// 一份销售快照背后的售价版本。网关用它构造 `PricingBasis`：`channel`、`model` 取自版本，`price` 是版本的 `id`，`cost` 和 `selling` 取自版本，`customer` 和 `at` 由网关给出（客户类型、请求到达时刻）。
pub trait Quoted {
    /// 快照计价所依据的售价版本，必须是请求时刻 `at` 生效的那一版，不能是别的渠道或别的模型的。
    fn version(&self) -> &SellingPriceVersion;
}

/// 账户余额、冻结、结算、释放与限额花费统计的钱包端口。
pub trait Wallet {
    /// 底层存储失败的错误类型。
    type Error;

    /// 返回账户在该 `currency` 下的真实可用余额（含负余额，不截断为 0）。`SignedMoney` 以 `i64` 最小单位表示，正余额上界为 `i64::MAX`（与持久化存储 `BIGINT` 一致，既有 `BIGINT` 余额天然落在范围内）；会导致余额超过 `i64::MAX` 的记账返回 `Overflow` 而非截断或回绕。
    ///
    /// # Errors
    ///
    /// 读不到该账号在该 `currency` 下的余额时返回 `WalletError::Storage`。
    fn balance(
        &self,
        account: &AccountId,
        currency: Currency,
    ) -> impl core::future::Future<Output = Result<SignedMoney, WalletError<Self::Error>>> + Send;

    /// 带 `cap` 时，在同一次冻结里原子地检查：该密钥自 `cap.since` 起已结算的花费，加上当前冻结，再加上 `amount`，不超过 `cap.limit`。`cap.limit` 与 `amount` 币种不同时直接拒绝，不换算。幂等按 `(account, request)` 隔离，两个账号可以有同一个 `RequestId`。成功时返回钱包生成的 `HoldId`，每次冻结一个新值。失败时没有 `HoldId`，调用方不得调用 `release`。账户可用余额为负时（含 `amount` 为 0）一律拒绝新冻结，充值使可用余额恢复非负且足够后自动恢复；冻结准入仅依据 `(account, currency)` 当前锁内的可用余额、冻结额与 `KeyCap`，`OverdraftLimitExceeded` 拒结不改余额与冻结并由告警与人工/充值补结处置。余额检查、限额检查、扣减可用余额、增加冻结额、写账本分录与登记未结束冻结必须按 `(account, currency)` 串行化并原子提交，与同账户并发的 `hold`、`settle`、`release` 和 `credit` 保持一致。
    ///
    /// # Errors
    ///
    /// 可用余额为负或小于 `amount` 时返回 `WalletError::Rejected(BillingRejection::InsufficientBalance)`。同一个 `account` 和 `request` 已经冻结过时返回 `WalletError::Rejected(BillingRejection::DuplicateRequest)`。超过限额时返回 `WalletError::Rejected(BillingRejection::LimitExceeded)`。币种不一致时返回 `WalletError::Rejected(BillingRejection::CurrencyMismatch)`。金额相加溢出时返回 `WalletError::Rejected(BillingRejection::Overflow)`。存储失败时返回 `WalletError::Storage`。
    fn hold(
        &self,
        account: &AccountId,
        request: &RequestId,
        key: &KeyId,
        cap: Option<KeyCap>,
        amount: Money,
    ) -> impl core::future::Future<Output = Result<HoldId, WalletError<Self::Error>>> + Send;

    /// 按实际用量结算并结束冻结，不再按冻结额封顶。实际金额小于等于冻结额时，没用完的部分退回可用余额；实际金额大于冻结额时，差额从可用余额补扣，允许可用余额进入小额负余额（USD 默认下限 `-$5.00`，即 `-5_000_000_000` 纳单位）。若补扣后可用余额低于负余额下限，拒绝结算并返回 `OverdraftLimitExceeded`，冻结保持未结束以便告警及充值后补结。实际用量已发生，`settle` 不因密钥 `KeyCap` 拒结或封顶，而是将完整结算金额计入该密钥的累计花费（`Wallet::spent`），若累计花费加上当前冻结与新冻结额超过 `KeyCap`（与 `Wallet::hold` 的 `<= cap.limit` 口径一致），该密钥后续的新 `Wallet::hold` 将被 `LimitExceeded` 拒绝。读取当前可用余额与冻结状态、校验负余额下限、补扣或退回差额、写入复式分录以及标记冻结已结束必须按 `(account, currency)` 串行化并原子提交，与同账户并发的 `hold`、`settle`、`release` 和 `credit` 互斥，防止多笔并发补扣叠加击穿负余额下限。`hold` 是 `Wallet::hold` 返回的那一笔 `HoldId`。`basis` 是这一笔按什么价算的。`settle` 写入的每一条分录，其 `Entry::basis` 都是 `Some(basis)`，与传入值相同，不得改写；冻结和释放写的分录是 `None`。
    ///
    /// # Errors
    ///
    /// 没有这个 `account` 和 `request` 的记录时返回 `WalletError::Rejected(BillingRejection::HoldNotFound)`。有未结束的冻结、但 `hold` 不是它的 `HoldId` 时返回 `WalletError::Rejected(BillingRejection::HoldMismatch)`，不结算、不释放。`amount.currency` 与冻结币种不同时返回 `WalletError::Rejected(BillingRejection::CurrencyMismatch)`。`amount.minor_units` 超过账本可表示上限（`i64::MAX`），或金额相加溢出，或 `basis.at`、`basis` 的 `cost` 与 `selling` 中任一单价超出可表示范围（超过 `i64::MAX`）时返回 `WalletError::Rejected(BillingRejection::Overflow)`（内存实现与持久化实现保持一致，不记为 `WalletError::Storage`）。实际金额超出冻结额且从可用余额补扣后会低于负余额下限时返回 `WalletError::Rejected(BillingRejection::OverdraftLimitExceeded)`，冻结保持未结束。已经结算过时返回 `WalletError::Rejected(BillingRejection::AlreadySettled)`。这笔冻结已经释放过时返回 `WalletError::Rejected(BillingRejection::AlreadyReleased)`。`basis` 的 `cost` 或 `selling` 中任一单价的币种不受支持（不是 `USD`，含全非 `USD` 与混用币种）时返回 `WalletError::Rejected(BillingRejection::UnsupportedCurrency)`。存储失败时返回 `WalletError::Storage`。没有未结束的冻结时不比较令牌。
    fn settle(
        &self,
        account: &AccountId,
        request: &RequestId,
        hold: &HoldId,
        amount: Money,
        basis: &PricingBasis,
    ) -> impl core::future::Future<Output = Result<(), WalletError<Self::Error>>> + Send;

    /// 用 `hold` 释放 `Wallet::hold` 返回的那一笔未结束冻结。`hold` 失败时没有 `HoldId`，不得调用本方法。校验 `HoldId`、退回可用余额、写入分录与标记冻结已释放必须按 `(account, currency)` 串行化并原子提交，与并发 `settle` 互斥。
    ///
    /// # Errors
    ///
    /// 没有这个 `account` 和 `request` 的记录时返回 `WalletError::Rejected(BillingRejection::HoldNotFound)`。有未结束的冻结、但 `hold` 不是它的 `HoldId` 时返回 `WalletError::Rejected(BillingRejection::HoldMismatch)`，不释放。已经释放过时返回 `WalletError::Rejected(BillingRejection::AlreadyReleased)`。已经结算过时返回 `WalletError::Rejected(BillingRejection::AlreadySettled)`。存储失败时返回 `WalletError::Storage`。没有未结束的冻结时不比较令牌。
    fn release(
        &self,
        account: &AccountId,
        request: &RequestId,
        hold: &HoldId,
    ) -> impl core::future::Future<Output = Result<(), WalletError<Self::Error>>> + Send;

    /// # Errors
    ///
    /// 没有这个 `account` 和 `request` 的冻结时返回 `WalletError::Rejected(BillingRejection::HoldNotFound)`。存储失败时返回 `WalletError::Storage`。
    fn held(
        &self,
        account: &AccountId,
        request: &RequestId,
    ) -> impl core::future::Future<Output = Result<Money, WalletError<Self::Error>>> + Send;

    /// 按传入的 `since` 统计该密钥在 `currency` 下已结算的花费，加上当前冻结中的金额。
    ///
    /// # Errors
    ///
    /// 金额相加溢出时返回 `WalletError::Rejected(BillingRejection::Overflow)`。读不到这些花费时返回 `WalletError::Storage`。
    fn spent(
        &self,
        key: &KeyId,
        currency: Currency,
        since: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Money, WalletError<Self::Error>>> + Send;

    /// 列出 `created_at` 早于 `cutoff` 的未结束冻结，按 `created_at`、账户、请求排序。`created_at` 等于 `cutoff` 的不在结果里。已结算和已释放的不在结果里。没有符合的冻结时返回空列表。每条 `hold` 都是 `Wallet::hold` 返回过的 `HoldId`，调用方可以把它原样交给 `settle` 或 `release`。`cutoff` 只限定查询范围，不表示这批冻结已经过期。
    ///
    /// # Errors
    ///
    /// 读不到这些冻结时返回 `WalletError::Storage`。
    fn open_holds_created_before(
        &self,
        cutoff: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Vec<PendingHold>, WalletError<Self::Error>>> + Send;
}

/// 仅追加复式分录的账本写入端口。
pub trait Ledger {
    /// 底层存储失败的错误类型。
    type Error;

    /// # Errors
    ///
    /// 借贷不平返回 `WalletError::Rejected(BillingRejection::Unbalanced)`。`Entry::basis` 中任一单价的币种不受支持（不是 `USD`，含全非 `USD` 与混用币种）返回 `WalletError::Rejected(BillingRejection::UnsupportedCurrency)`。金额相加溢出，或 `Entry::basis` 的时刻 `at` 或任一单价超出可表示范围（超过 `i64::MAX`）返回 `WalletError::Rejected(BillingRejection::Overflow)`。混用币种返回 `WalletError::Rejected(BillingRejection::CurrencyMismatch)`。存储失败返回 `WalletError::Storage`。
    fn record(
        &self,
        entries: &[Entry],
    ) -> impl core::future::Future<Output = Result<(), WalletError<Self::Error>>> + Send;
}

/// 账户开户与管理员入账的资金端口。
pub trait Funding {
    /// 底层存储失败的错误类型。
    type Error;

    /// 为 `account` 在 `currency` 下开户。第一次返回 `Opened::Created`，余额为 0。同一账户同一币种再开返回 `Opened::AlreadyOpen`，不改余额，也不写账本行。
    ///
    /// # Errors
    ///
    /// 实现不接受该 `currency` 时返回 `FundingError::Rejected(FundingRejection::UnsupportedCurrency)`。存储失败时返回 `FundingError::Storage`。
    fn open_account(
        &self,
        account: &AccountId,
        currency: Currency,
    ) -> impl core::future::Future<Output = Result<Opened, FundingError<Self::Error>>> + Send;

    /// 把 `amount` 记入已开户的账户。金额用 `Money` 的整数最小单位，不用浮点；单笔充值金额 `amount.minor_units` 不得超过 `i64::MAX`（确保入账分录可写入 `BIGINT`），且充值后可用余额加上该账户当前未结束冻结总额（`available + held + amount`）亦不得超过 `i64::MAX`（任一超出均返回 `FundingRejection::Overflow`），确保已接受的充值既可入账也不会阻塞既有未结束冻结的退回或释放。升级启用本契约前，必须对所有既有账户校验 `available + held <= i64::MAX` 并先核销或清理超界记录，避免既有未结束冻结在释放时溢出。同一账户的同一个 `CreditId` 只入一次：金额相同返回 `Credited::AlreadyApplied`，不再追加分录；金额不同被拒绝，已有分录保持原样。返回 `Credited::Applied` 时，只追加两条金额相等的分录，这两条分录和该 `CreditId` 的幂等记录必须原子地一起提交，并与同账户并发的 `Wallet` 操作按 `(account, currency)` 串行化：借 `LedgerAccount::Funding`、贷同一个 `account` 的 `LedgerAccount::Available(account)`，`reference` 都是同一个 `EntryRef::Credit`，`key` 为 `None`。并发调用或存储失败后的重试，同一账户的同一个 `CreditId` 最多只留下一对完整分录。不修改已有账本行。
    ///
    /// # Errors
    ///
    /// 单号为空时返回 `FundingError::Rejected(FundingRejection::EmptyCreditId)`。`amount.minor_units` 为 0 时返回 `FundingError::Rejected(FundingRejection::ZeroAmount)`。`Money` 的最小单位是 `u64`，非正金额即 0。实现不接受 `amount.currency` 时返回 `FundingError::Rejected(FundingRejection::UnsupportedCurrency)`。该单号已经入过不同金额时返回 `FundingError::Rejected(FundingRejection::ConflictingCredit)`。该账户该币种尚未开户时返回 `FundingError::Rejected(FundingRejection::NotOpened)`。金额相加溢出时返回 `FundingError::Rejected(FundingRejection::Overflow)`。返回 `FundingError::Storage` 时不得留下单边分录，也不得只写幂等记录而没有那对分录。
    fn credit(
        &self,
        account: &AccountId,
        credit: &CreditId,
        amount: Money,
    ) -> impl core::future::Future<Output = Result<Credited, FundingError<Self::Error>>> + Send;
}

/// 官网价、渠道折扣、售价的版本存储。只插入，不改已有行，也没有删除。
///
/// 查询键：官网价是（平台，官网模型），折扣是（渠道，`DiscountScope`），售价是（渠道，模型）。给定查询键和时刻，返回 `effective_at` 小于或等于该时刻、且生效时间最晚的一条。同一查询键、同一 `effective_at` 不能再插入。查不到时不回退到其他平台、渠道或模型。
pub trait PriceVersions {
    /// 存储失败的细节。业务拒绝走 `PriceVersionError::Rejected`。
    type Error;

    /// # Errors
    ///
    /// 同一平台、同一官网模型、同一 `effective_at` 已有版本时返回 `PriceVersionRejection::DuplicateEffectiveAt`。存储失败时返回 `PriceVersionError::Storage`。
    fn insert_official(
        &self,
        version: OfficialPriceVersion,
    ) -> impl core::future::Future<Output = Result<(), PriceVersionError<Self::Error>>> + Send;

    /// # Errors
    ///
    /// 没有当时生效的官网价时返回 `PriceVersionRejection::NoEffectiveVersion`。存储失败时返回 `PriceVersionError::Storage`。
    fn official_at(
        &self,
        platform: &PlatformId,
        model: &ModelId,
        at: UnixMillis,
    ) -> impl core::future::Future<
        Output = Result<OfficialPriceVersion, PriceVersionError<Self::Error>>,
    > + Send;

    /// # Errors
    ///
    /// 同一渠道、同一 `DiscountScope`、同一 `effective_at` 已有版本时返回 `PriceVersionRejection::DuplicateEffectiveAt`。存储失败时返回 `PriceVersionError::Storage`。
    fn insert_discount(
        &self,
        version: DiscountVersion,
    ) -> impl core::future::Future<Output = Result<(), PriceVersionError<Self::Error>>> + Send;

    /// # Errors
    ///
    /// 没有当时生效的折扣时返回 `PriceVersionRejection::NoEffectiveVersion`。存储失败时返回 `PriceVersionError::Storage`。
    fn discount_at(
        &self,
        channel: &ChannelId,
        scope: &DiscountScope,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<DiscountVersion, PriceVersionError<Self::Error>>> + Send;

    /// # Errors
    ///
    /// 同一渠道、同一模型、同一 `effective_at` 已有版本时返回 `PriceVersionRejection::DuplicateEffectiveAt`。存储失败时返回 `PriceVersionError::Storage`。
    fn insert_selling(
        &self,
        version: SellingPriceVersion,
    ) -> impl core::future::Future<Output = Result<(), PriceVersionError<Self::Error>>> + Send;

    /// # Errors
    ///
    /// 没有当时生效的售价时返回 `PriceVersionRejection::NoEffectiveVersion`。存储失败时返回 `PriceVersionError::Storage`。
    fn selling_at(
        &self,
        channel: &ChannelId,
        model: &ModelId,
        at: UnixMillis,
    ) -> impl core::future::Future<
        Output = Result<SellingPriceVersion, PriceVersionError<Self::Error>>,
    > + Send;
}

use crate::errors::AccountingError;
use crate::model::{
    BillPage, BillQuery, Discrepancy, InvoiceLine, PriceInput, PriceLineage, PriceReview,
    PriceTarget, RefreshResult, UsageRecord,
};
use kernel::model::Period;

/// 读写以账户、请求号和冻结令牌为边界。分录只可追加。
pub trait Statements {
    /// 同冻结同依据重放不新增记录，异值拒绝。非缓存输入不含命中，推理只计入输出一次。不能将缺失用量写为零。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn record_usage(
        &self,
        reading: UsageRecord,
    ) -> impl core::future::Future<Output = Result<(), AccountingError>> + Send;
    /// 返回原始三类计数、来源及冻结关联，缺证不得替换成当前价格。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn usage(
        &self,
        account: AccountId,
        request: RequestId,
    ) -> impl core::future::Future<Output = Result<UsageRecord, AccountingError>> + Send;
    /// 按账户与入账区间稳定分页，越权或游标错配拒绝。已纠正的原分录依然存在。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn entries(
        &self,
        query: BillQuery,
    ) -> impl core::future::Future<Output = Result<BillPage, AccountingError>> + Send;
    /// 追踪实际渠道及原计价版本到来源，禁用当前版本填补历史缺口。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn trace(
        &self,
        account: AccountId,
        request: RequestId,
    ) -> impl core::future::Future<Output = Result<PriceLineage, AccountingError>> + Send;
    /// 同一快照核对借贷、期初期末、在途及冻结。失败与无差异分开，复核不修改历史。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn reconcile(
        &self,
        account: AccountId,
        currency: Currency,
        period: Period,
    ) -> impl core::future::Future<Output = Result<Vec<Discrepancy>, AccountingError>> + Send;
    /// 校验原渠道和尝试归属。重复、缺失、金额或币种不符逐项报告，不据此付款。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn match_invoice(
        &self,
        account: AccountId,
        invoice: Vec<InvoiceLine>,
    ) -> impl core::future::Future<Output = Result<Vec<Discrepancy>, AccountingError>> + Send;
}

/// 按请求时刻确定版本。异常候选不得覆盖已生效版本。
pub trait PricePublication {
    /// 只接收获准来源且保存版本及采集凭据引用，解析失败拒绝发布。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn official(
        &self,
        platform: PlatformId,
        model: ModelId,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<OfficialPriceVersion, AccountingError>> + Send;
    /// 只读取授权折扣。范围错配、分母为零或来源无效均拒绝。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn discount(
        &self,
        channel: ChannelId,
        scope: DiscountScope,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<DiscountVersion, AccountingError>> + Send;
    /// 只用获批整数比例和舍入规则。核对来源与时刻，区分版本进价与实际采购费用。拒绝溢出。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn calculate(
        &self,
        target: PriceTarget,
        official: OfficialPriceVersion,
        discount: DiscountVersion,
        policy: String,
    ) -> impl core::future::Future<Output = Result<PriceLineage, AccountingError>> + Send;
    /// 未生效、过期或来源错误不替换旧价。异常跳变和非法零价隔离，同一来源版本幂等。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn refresh(
        &self,
        target: PriceTarget,
        candidate: PriceInput,
    ) -> impl core::future::Future<Output = Result<RefreshResult, AccountingError>> + Send;
    /// 核实运营权限、原单和版本。重复同决定只能生效一次，相反决定拒绝，保留审计。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn review(
        &self,
        pending: String,
        actor: String,
        decision: PriceReview,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<RefreshResult, AccountingError>> + Send;
    /// 仅取生效时间不晚于请求时刻的最新匹配版本，缺价不得回退到其他模型或渠道。
    ///
    /// # Errors
    /// 违反上述条件返回 `AccountingError`，无法确认结果时不得当作成功。
    fn at(
        &self,
        target: PriceTarget,
    ) -> impl core::future::Future<Output = Result<PriceLineage, AccountingError>> + Send;
}
