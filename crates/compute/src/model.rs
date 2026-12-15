use kernel::model::{AccountId, Assignment, NodeId, Period, UnixMillis, WorkloadId};

/// 只有重新校验后才可恢复准入。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum NodeState {
    /// 未核验。
    Checking,
    /// 接受新任务。
    Online,
    /// 排空。
    Draining,
    /// 维护。
    Maintenance,
    /// 离线。
    Offline,
}

/// 新鲜且受信的设备检查。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Health {
    /// 未观测。
    Unknown,
    /// 可用。
    Ready,
    /// 已隔离。
    Quarantined,
}

/// 对端身份与可信节点绑定。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NodeRegistration {
    /// 节点。
    pub node: NodeId,
    /// 短期身份引用。
    pub identity: String,
    /// 允许区域。
    pub region: String,
    /// 防重放代次。
    pub revision: u64,
    /// 注册截止。
    pub expires: UnixMillis,
}

impl NodeRegistration {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        node: NodeId,
        identity: String,
        region: String,
        revision: u64,
        expires: UnixMillis,
    ) -> Self {
        Self {
            node,
            identity,
            region,
            revision,
            expires,
        }
    }
}

/// 区分宿主和容器可用核数。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cpu {
    /// 物理核。
    pub physical: Option<u32>,
    /// 逻辑线程。
    pub logical: u32,
    /// 容器限制，千分之一核。
    pub quota_milli: Option<u64>,
    /// 已核实可分配量。
    pub available_milli: u64,
}

impl Cpu {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        physical: Option<u32>,
        logical: u32,
        quota_milli: Option<u64>,
        available_milli: u64,
    ) -> Self {
        Self {
            physical,
            logical,
            quota_milli,
            available_milli,
        }
    }
}

/// 主机字节数。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Memory {
    /// 宿主内存。
    pub total: u64,
    /// 实际可用。
    pub available: u64,
    /// 容器约束。
    pub container_limit: Option<u64>,
}

impl Memory {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(total: u64, available: u64, container_limit: Option<u64>) -> Self {
        Self {
            total,
            available,
            container_limit,
        }
    }
}

/// 独立挂载卷。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Volume {
    /// 卷标识。
    pub id: String,
    /// 剩余字节。
    pub free_bytes: u64,
    /// 预留字节。
    pub reserved_bytes: u64,
    /// 允许下载写入。
    pub writable: bool,
}

impl Volume {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(id: String, free_bytes: u64, reserved_bytes: u64, writable: bool) -> Self {
        Self {
            id,
            free_bytes,
            reserved_bytes,
            writable,
        }
    }
}

/// 每卡独立采样。缺失不代表空闲。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Gpu {
    /// 稳定设备号。
    pub id: String,
    /// 架构。
    pub architecture: String,
    /// 驱动。
    pub driver: String,
    /// 显存总量。
    pub total_bytes: u64,
    /// 扣除占用和未反映在驱动读数内的预留后的显存。
    pub available_bytes: u64,
    /// 观测窗口。
    pub window: Period,
    /// GPU 利用率，万分比。
    pub utilization_bps: Option<u16>,
    /// 毫摄氏度。
    pub temperature_mc: Option<i32>,
    /// 当前毫瓦。
    pub power_mw: Option<u64>,
    /// 功率上限毫瓦。
    pub limit_mw: Option<u64>,
    /// 当前健康。
    pub health: Health,
}

impl Gpu {
    /// 按参数原值构造记录。
    /// `device` 依次为 `id`、`architecture`、`driver`。
    /// `memory` 依次为 `total_bytes`、`available_bytes`。
    /// `telemetry` 依次为 `utilization_bps`、`temperature_mc`、`power_mw`、`limit_mw`。
    #[must_use]
    pub fn new(
        device: (String, String, String),
        memory: (u64, u64),
        window: Period,
        telemetry: (Option<u16>, Option<i32>, Option<u64>, Option<u64>),
        health: Health,
    ) -> Self {
        let (id, architecture, driver) = device;
        let (total_bytes, available_bytes) = memory;
        let (utilization_bps, temperature_mc, power_mw, limit_mw) = telemetry;
        Self {
            id,
            architecture,
            driver,
            total_bytes,
            available_bytes,
            window,
            utilization_bps,
            temperature_mc,
            power_mw,
            limit_mw,
            health,
        }
    }
}

/// 节点资源快照，过期不能用于分配。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Inventory {
    /// 采样节点。
    pub node: NodeId,
    /// 采样时刻。
    pub at: UnixMillis,
    /// 库存版本。
    pub revision: u64,
    /// 可用处理器。
    pub cpu: Cpu,
    /// 主存。
    pub memory: Memory,
    /// 存储。
    pub volumes: Vec<Volume>,
    /// 无卡为空列表，缺失为检测失败。
    pub gpus: Option<Vec<Gpu>>,
}

impl Inventory {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        node: NodeId,
        at: UnixMillis,
        revision: u64,
        cpu: Cpu,
        memory: Memory,
        volumes: Vec<Volume>,
        gpus: Option<Vec<Gpu>>,
    ) -> Self {
        Self {
            node,
            at,
            revision,
            cpu,
            memory,
            volumes,
            gpus,
        }
    }
}

/// 预留前需逐项满足，设备数量允许为零。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Demand {
    /// 隔离账户。
    pub account: AccountId,
    /// 原工作负载。
    pub workload: WorkloadId,
    /// 驻留要求。
    pub region: String,
    /// 引擎与能力版本。
    pub engine: String,
    /// 卡数。
    pub devices: u32,
    /// 每卡所需显存。
    pub per_device_bytes: u64,
    /// 所需计算量。
    pub cpu_milli: u64,
    /// 主存需求。
    pub memory_bytes: u64,
    /// 下载及解压空间。
    pub storage_bytes: u64,
}

impl Demand {
    /// 按参数原值构造记录。
    /// `workload_identity` 依次为 `account`、`workload`、`region`、`engine`。
    /// `accelerators` 依次为 `devices`、`per_device_bytes`。
    /// `host` 依次为 `cpu_milli`、`memory_bytes`、`storage_bytes`。
    #[must_use]
    pub fn new(
        workload_identity: (AccountId, WorkloadId, String, String),
        accelerators: (u32, u64),
        host: (u64, u64, u64),
    ) -> Self {
        let (account, workload, region, engine) = workload_identity;
        let (devices, per_device_bytes) = accelerators;
        let (cpu_milli, memory_bytes, storage_bytes) = host;
        Self {
            account,
            workload,
            region,
            engine,
            devices,
            per_device_bytes,
            cpu_milli,
            memory_bytes,
            storage_bytes,
        }
    }
}

/// 同一工作负载只能有一个有效持有者。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Allocation {
    /// 持有者。
    pub owner: Assignment,
    /// 设备集合。
    pub devices: Vec<String>,
    /// 目标卷。
    pub volume: String,
    /// 已预留资源。
    pub demand: Demand,
    /// 失效时刻。
    pub expiry: UnixMillis,
}

impl Allocation {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        owner: Assignment,
        devices: Vec<String>,
        volume: String,
        demand: Demand,
        expiry: UnixMillis,
    ) -> Self {
        Self {
            owner,
            devices,
            volume,
            demand,
            expiry,
        }
    }
}
