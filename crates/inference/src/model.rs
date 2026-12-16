use kernel::model::{ArtifactDigest, Assignment, ModelId, UnixMillis};

/// 可部署制品的不可变标识。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Artifact {
    /// 官网模型。
    pub model: ModelId,
    /// 授权来源。
    pub source: String,
    /// 锁定版本。
    pub version: String,
    /// 可信清单摘要。
    pub digest: ArtifactDigest,
    /// 有序分片摘要。
    pub shards: Vec<ArtifactDigest>,
}

impl Artifact {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        model: ModelId,
        source: String,
        version: String,
        digest: ArtifactDigest,
        shards: Vec<ArtifactDigest>,
    ) -> Self {
        Self {
            model,
            source,
            version,
            digest,
            shards,
        }
    }
}

/// 只允许续同一对象版本。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Checkpoint {
    /// 原制品。
    pub artifact: Artifact,
    /// 分片序号。
    pub part: u32,
    /// 远端对象版本。
    pub source_version: String,
    /// 已核验前缀。
    pub verified_bytes: u64,
    /// 前缀摘要。
    pub prefix: ArtifactDigest,
}

impl Checkpoint {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        artifact: Artifact,
        part: u32,
        source_version: String,
        verified_bytes: u64,
        prefix: ArtifactDigest,
    ) -> Self {
        Self {
            artifact,
            part,
            source_version,
            verified_bytes,
            prefix,
        }
    }
}

/// 所需引擎能力。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EngineProfile {
    /// 精确引擎及版本。
    pub engine: String,
    /// 硬件架构。
    pub architecture: String,
    /// 驱动版本。
    pub driver: String,
    /// 指定精度。
    pub precision: String,
    /// 请求协议。
    pub protocol: String,
}

impl EngineProfile {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        engine: String,
        architecture: String,
        driver: String,
        precision: String,
        protocol: String,
    ) -> Self {
        Self {
            engine,
            architecture,
            driver,
            precision,
            protocol,
        }
    }
}

/// 按固定上下文和并发估算的字节数。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Budget {
    /// 权重。
    pub weights: u64,
    /// 上下文缓存。
    pub cache: u64,
    /// 引擎工作区。
    pub workspace: u64,
    /// 安全余量。
    pub reserve: u64,
}

impl Budget {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(weights: u64, cache: u64, workspace: u64, reserve: u64) -> Self {
        Self {
            weights,
            cache,
            workspace,
            reserve,
        }
    }
}

/// 原分配与原制品必须始终相符。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Deployment {
    /// 持有者。
    pub owner: Assignment,
    /// 目标制品。
    pub artifact: Artifact,
    /// 运行能力。
    pub engine: EngineProfile,
    /// 期望版本。
    pub generation: u64,
}

impl Deployment {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        owner: Assignment,
        artifact: Artifact,
        engine: EngineProfile,
        generation: u64,
    ) -> Self {
        Self {
            owner,
            artifact,
            engine,
            generation,
        }
    }
}

/// 重启观察的实际阶段。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Phase {
    /// 已分配。
    Reserved,
    /// 已校验。
    Prepared,
    /// 启动。
    Starting,
    /// 正确模型已就绪。
    Ready,
    /// 目录可见。
    Published,
    /// 已摘除。
    Draining,
    /// 已确认停止。
    Stopped,
    /// 待恢复。
    Failed,
}

/// 健康探测证据。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Probe {
    /// 实际运行版本。
    pub deployment: Deployment,
    /// 进程存活。
    pub alive: bool,
    /// 指定模型推理成功。
    pub inference_ready: bool,
    /// 检查时刻。
    pub at: UnixMillis,
}

impl Probe {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(deployment: Deployment, alive: bool, inference_ready: bool, at: UnixMillis) -> Self {
        Self {
            deployment,
            alive,
            inference_ready,
            at,
        }
    }
}

/// 不能绕过租户核验。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CacheAction {
    /// 获得引用。
    Acquire,
    /// 释放引用。
    Release,
    /// 清理无人使用的缓存。
    Evict,
}
