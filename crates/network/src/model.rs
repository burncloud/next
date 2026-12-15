use kernel::model::{AccountId, ArtifactDigest, Assignment, NodeId, UnixMillis};

/// 由注册表验证的候选地址。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Address {
    /// IPv4。
    V4([u8; 4]),
    /// IPv6。
    V6([u8; 16]),
}

/// 单个租户的短期节点声明。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Peer {
    /// 节点。
    pub node: NodeId,
    /// 所属隔离域。
    pub account: AccountId,
    /// 所属区域。
    pub region: String,
    /// 授权地址。
    pub addresses: Vec<Endpoint>,
    /// 身份引用。
    pub identity_ref: String,
    /// 单调版本。
    pub sequence: u64,
    /// 过期时刻。
    pub expires: UnixMillis,
}

impl Peer {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        node: NodeId,
        account: AccountId,
        region: String,
        addresses: Vec<Endpoint>,
        identity_ref: String,
        sequence: u64,
        expires: UnixMillis,
    ) -> Self {
        Self {
            node,
            account,
            region,
            addresses,
            identity_ref,
            sequence,
            expires,
        }
    }
}

/// 必须在两端校验租户身份和区域策略。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Link {
    /// 起点。
    pub from: Peer,
    /// 目标。
    pub to: Peer,
    /// 批准的区域策略引用。
    pub policy: String,
    /// 总截止时间。
    pub deadline: UnixMillis,
}

impl Link {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(from: Peer, to: Peer, policy: String, deadline: UnixMillis) -> Self {
        Self {
            from,
            to,
            policy,
            deadline,
        }
    }
}

/// 转发也必须端到端加密。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Path {
    /// 直连。
    Direct(Endpoint),
    /// 获准的穿透路径。
    Traversed(Endpoint),
    /// 经受信中继。
    Relay(NodeId),
}

/// 禁止通过未认证链路发送工作负载。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Session {
    /// 绑定端点。
    pub link: Link,
    /// 当前路径。
    pub path: Path,
    /// 密钥轮换代次。
    pub key_epoch: u64,
    /// 无敏感内容的选路原因。
    pub reason: String,
    /// 会话有效期。
    pub expires: UnixMillis,
}

impl Session {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        link: Link,
        path: Path,
        key_epoch: u64,
        reason: String,
        expires: UnixMillis,
    ) -> Self {
        Self {
            link,
            path,
            key_epoch,
            reason,
            expires,
        }
    }
}

/// 只用于测量方向一致且未失效的已认证链路。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LinkSample {
    /// 观测截止。
    pub at: UnixMillis,
    /// 样本数。
    pub count: u64,
    /// 延迟中位微秒。
    pub p50_us: u64,
    /// 延迟高分位微秒。
    pub p95_us: u64,
    /// 上传有效字节每秒。
    pub upload_bytes_s: u128,
    /// 下载有效字节每秒。
    pub download_bytes_s: u128,
}

impl LinkSample {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        at: UnixMillis,
        count: u64,
        p50_us: u64,
        p95_us: u64,
        upload_bytes_s: u128,
        download_bytes_s: u128,
    ) -> Self {
        Self {
            at,
            count,
            p50_us,
            p95_us,
            upload_bytes_s,
            download_bytes_s,
        }
    }
}

/// 失联不代表失败。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TaskState {
    /// 有效执行者。
    Running(Assignment),
    /// 结果不明。
    Unknown(Assignment),
    /// 已提交结果摘要。
    Completed(ArtifactDigest),
    /// 确认未执行。
    NotExecuted,
}

/// 暂缓功能，仅提供技术边界，不授权开通互联。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Affinity {
    /// 未获准。
    Disabled,
    /// 仅供评估的候选节点。
    Candidate(NodeId),
}

/// 传输方式与地址端口共同决定候选端点。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Transport {
    /// 受保护的 TCP 连接。
    Tcp,
    /// 受保护的 QUIC 连接。
    Quic,
}

/// 不允许只凭公网 IP 认定节点身份或复用映射。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Endpoint {
    /// 可达地址。
    pub address: Address,
    /// 有效非零端口。
    pub port: core::num::NonZeroU16,
    /// 已批准协议。
    pub transport: Transport,
}

impl Endpoint {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(address: Address, port: core::num::NonZeroU16, transport: Transport) -> Self {
        Self {
            address,
            port,
            transport,
        }
    }
}
