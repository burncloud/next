use crate::errors::InterfaceError;
use crate::model::{
    BalanceView, BillView, Case, CreditView, EntryPoint, Filters, KeyView, Offer, Page,
    PageRequest, Resolution, Statistics, Support, UsageView,
};
use billing::model::PriceReview;
use identity::model::{
    AccountState, Authentication, Authorization, IssuedKey, Registration, SessionCheck,
    SessionSecret,
};
use kernel::model::{
    AccountId, ChannelId, CreditId, Currency, CustomerType, KeyId, ModelId, Money,
};
use operations::model::Status;
use supply::model::{Availability, ModelRoute};

/// 承载层共用业务端口。不得因为入口不同绕过授权。
pub trait ClientSurface {
    /// HTTP 使用明确版本，Rust SDK 保留结构化错误，CLI 失败退出非零，Ratatui 退出清凭据。Ratzilla 只允许桌面浏览器同源 HTTPS 和中英界面，独立桌面未批准禁用。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn support(
        &self,
        entry: EntryPoint,
    ) -> impl core::future::Future<Output = Result<Support, InterfaceError>> + Send;
}

/// 会话由入口验证。租户始终取自当前有效客户会话，不接受账户覆盖。
pub trait CustomerApi {
    /// 认证与开户完成后方可成功，重复操作不得多开钱包。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn register(
        &self,
        registration: Registration,
    ) -> impl core::future::Future<Output = Result<AccountId, InterfaceError>> + Send;
    /// 仅客户入口签发，过期、注销和停用即时使旧令牌失效。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn login(
        &self,
        input: Authentication,
    ) -> impl core::future::Future<Output = Result<SessionSecret, InterfaceError>> + Send;
    /// 注销当前会话并清除本地认证状态，不影响其他账户。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn logout(
        &self,
        session: SessionCheck,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
    /// 仅列出本账户的密钥标识、前缀和状态。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn keys(
        &self,
        session: SessionCheck,
    ) -> impl core::future::Future<Output = Result<Vec<KeyView>, InterfaceError>> + Send;
    /// 按账户和操作号幂等，重复请求返回 Conflict 且不再签发。仅首次创建成功可返回明文，禁止日志、持久化和重放明文。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn issue(
        &self,
        operation: String,
        session: SessionCheck,
    ) -> impl core::future::Future<Output = Result<IssuedKey, InterfaceError>> + Send;
    /// 以客户会话和原操作号只读查询签发回执。仅返回可用于查找或吊销的标识。
    /// 确认未登记才可返回 None。禁止按标识重取明文，后续重试不得更换操作号。
    ///
    /// # Errors
    /// 会话或来源错误时拒绝。未决或无法确认返回 `InterfaceError::Unavailable`。
    fn issue_receipt(
        &self,
        operation: String,
        session: SessionCheck,
    ) -> impl core::future::Future<Output = Result<Option<KeyId>, InterfaceError>> + Send;
    /// 仅限本人密钥。吊销不可逆，禁用后拒绝再次推理。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn deactivate(
        &self,
        session: SessionCheck,
        key: KeyId,
        revoke: bool,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
    /// 取真实账户可用及冻结，不能将欠款归零。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn balance(
        &self,
        session: SessionCheck,
        currency: Currency,
    ) -> impl core::future::Future<Output = Result<BalanceView, InterfaceError>> + Send;
    /// 同一充值号只显示一次实际入账，不能将充值金额计作销售收入。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn credits(
        &self,
        session: SessionCheck,
        query: PageRequest,
    ) -> impl core::future::Future<Output = Result<Page<CreditView>, InterfaceError>> + Send;
    /// 按请求返回三类用量和估算标识，不从金额反推。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn usage(
        &self,
        session: SessionCheck,
        query: PageRequest,
    ) -> impl core::future::Future<Output = Result<Page<UsageView>, InterfaceError>> + Send;
    /// 同一账户稳定分页，从实际扣费追踪原版本，绝不重新定价。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn bills(
        &self,
        session: SessionCheck,
        query: PageRequest,
    ) -> impl core::future::Future<Output = Result<Page<BillView>, InterfaceError>> + Send;
    /// 只列至少一个已上架、有映射且可计价的模型，按官网名去重。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn models(
        &self,
        session: SessionCheck,
    ) -> impl core::future::Future<Output = Result<Vec<ModelId>, InterfaceError>> + Send;
    /// 仅限匹配模型当前有效售价，禁止候选价、折扣或采购成本。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn prices(
        &self,
        session: SessionCheck,
        model: ModelId,
    ) -> impl core::future::Future<Output = Result<Vec<Offer>, InterfaceError>> + Send;
    /// 作用于本账户的全部密钥，禁止请求级策略覆盖。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn preference(
        &self,
        session: SessionCheck,
        customer: CustomerType,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
}

/// 每项执行前复核受信授权、当前角色和目标。资金、补结及敏感操作保留审批和审计。
pub trait OperatorApi {
    /// 仅按授权目标查询当前状态，操作人和账户均从已核实授权读取。
    ///
    /// # Errors
    /// 目标越权、已撤权或不存在时拒绝，不披露其他账户信息。
    fn customer_state(
        &self,
        auth: Authorization,
    ) -> impl core::future::Future<Output = Result<AccountState, InterfaceError>> + Send;
    /// 只变更授权目标，禁止越权停用或提前启用。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn customer(
        &self,
        auth: Authorization,
        state: AccountState,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
    /// 只查询核准渠道状态。登记及凭据变更走原审批流程，不开放写入口。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn channel(
        &self,
        auth: Authorization,
        channel: ChannelId,
    ) -> impl core::future::Future<Output = Result<Availability, InterfaceError>> + Send;
    /// 按精确映射及有效价格上下架，禁止跨渠道覆盖。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn listing(
        &self,
        auth: Authorization,
        route: ModelRoute,
        listed: bool,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
    /// 校验运营权限与原候选，重放不得二次生效。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn review(
        &self,
        auth: Authorization,
        candidate: String,
        decision: PriceReview,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
    /// 核原账户、币种、金额及审批号。同单同额幂等，异值拒绝。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn credit(
        &self,
        auth: Authorization,
        credit: CreditId,
        amount: Money,
        approval: String,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
    /// 按权限列出待核、待补结及待释放，禁止混用。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn cases(
        &self,
        auth: Authorization,
        query: PageRequest,
    ) -> impl core::future::Future<Output = Result<Page<Case>, InterfaceError>> + Send;
    /// 从服务端复核原冻结及金额，拒绝改额、错凭证、已确认费用转释放与重复入账。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn resolve(
        &self,
        auth: Authorization,
        order: Case,
        action: Resolution,
        approval: String,
    ) -> impl core::future::Future<Output = Result<(), InterfaceError>> + Send;
    /// 分别呈现各服务的存活、依赖就绪与历史状态，失联不可填为健康。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn health(
        &self,
        auth: Authorization,
        query: PageRequest,
    ) -> impl core::future::Future<Output = Result<Page<Status>, InterfaceError>> + Send;
    /// 按账户、模型、实际渠道和时间聚合。成功率分母为非重复请求量，零样本不计算。
    ///
    /// # Errors
    /// 违反上述条件返回 `InterfaceError`，无法确认结果时不得当作成功。
    fn statistics(
        &self,
        auth: Authorization,
        filters: Filters,
        currency: Currency,
    ) -> impl core::future::Future<Output = Result<Statistics, InterfaceError>> + Send;
}
