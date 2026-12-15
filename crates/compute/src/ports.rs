use crate::errors::PlacementError;
use crate::model::{Allocation, Demand, Health, Inventory, NodeRegistration, NodeState};
use kernel::model::{Assignment, NodeId, UnixMillis};

/// 注册与采集分离，只有受信且未过期的节点可承接工作。
pub trait Nodes {
    /// 校验身份、区域、有效期与代次。重放不增加容量。
    ///
    /// # Errors
    /// 违反上述条件返回 `PlacementError`，无法确认结果时不得当作成功。
    fn register(
        &self,
        registration: NodeRegistration,
    ) -> impl core::future::Future<Output = Result<NodeState, PlacementError>> + Send;
    /// 按设备返回新鲜快照，CPU、主存、可写卷和显存单独核验。缺失与真实零分开。
    ///
    /// # Errors
    /// 违反上述条件返回 `PlacementError`，无法确认结果时不得当作成功。
    fn observe(
        &self,
        node: NodeId,
        now: UnixMillis,
    ) -> impl core::future::Future<Output = Result<Inventory, PlacementError>> + Send;
    /// 拒绝过期心跳，连续故障停止新准入。短抖动不得触发重复执行或清除设备隔离。
    ///
    /// # Errors
    /// 违反上述条件返回 `PlacementError`，无法确认结果时不得当作成功。
    fn heartbeat(
        &self,
        node: NodeId,
        revision: u64,
        at: UnixMillis,
    ) -> impl core::future::Future<Output = Result<NodeState, PlacementError>> + Send;
    /// 隔离故障卡。只有更新的显式复检可解除隔离，旧版本和普通采样不能覆盖故障。
    ///
    /// # Errors
    /// 违反上述条件返回 `PlacementError`，无法确认结果时不得当作成功。
    fn check_device(
        &self,
        node: NodeId,
        gpu: String,
        health: Health,
        revision: u64,
    ) -> impl core::future::Future<Output = Result<Health, PlacementError>> + Send;
    /// 先停止新准入并排空任务，未清空时不得进入维护，恢复需重新验证。
    ///
    /// # Errors
    /// 违反上述条件返回 `PlacementError`，无法确认结果时不得当作成功。
    fn maintenance(
        &self,
        node: NodeId,
        expected: u64,
        target: NodeState,
    ) -> impl core::future::Future<Output = Result<NodeState, PlacementError>> + Send;
}

/// 在同一库存版本内检查资源并提交唯一预留。
pub trait Placement {
    /// 核实身份、隔离、区域、引擎与每项资源。并发竞争最后一份只成功一次，不得重复扣除已反映在实测值中的资源。
    ///
    /// # Errors
    /// 违反上述条件返回 `PlacementError`，无法确认结果时不得当作成功。
    fn reserve(
        &self,
        node: NodeId,
        demand: Demand,
        revision: u64,
    ) -> impl core::future::Future<Output = Result<Allocation, PlacementError>> + Send;
    /// 按原代次和停止凭据回收，未确认停止不释放，拒绝旧代次，重放不重复增容。
    ///
    /// # Errors
    /// 违反上述条件返回 `PlacementError`，无法确认结果时不得当作成功。
    fn release(
        &self,
        owner: Assignment,
        stop_proof: String,
    ) -> impl core::future::Future<Output = Result<(), PlacementError>> + Send;
}
