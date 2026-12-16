use kernel::model::{AccountId, ArtifactDigest, Assignment, NodeId, RequestId, UnixMillis};

/// 外部签名引用，验签须覆盖领域、版本、规范化载荷与时效。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Envelope {
    /// 证明用途。
    pub domain: String,
    /// 编码版本。
    pub schema: String,
    /// 原始载荷摘要。
    pub payload: ArtifactDigest,
    /// 受信签名密钥标识。
    pub key_id: String,
    /// 签名。
    pub signature: Vec<u8>,
    /// 签发时间。
    pub at: UnixMillis,
    /// 截止时刻。
    pub expires: UnixMillis,
}

impl Envelope {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        domain: String,
        schema: String,
        payload: ArtifactDigest,
        key_id: String,
        signature: Vec<u8>,
        at: UnixMillis,
        expires: UnixMillis,
    ) -> Self {
        Self {
            domain,
            schema,
            payload,
            key_id,
            signature,
            at,
            expires,
        }
    }
}

/// 由受信签发方证明归属。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Subject {
    /// 节点。
    pub node: NodeId,
    /// 账户。
    pub account: AccountId,
    /// 信任根引用。
    pub issuer: String,
    /// 当前身份版本。
    pub revision: u64,
}

impl Subject {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(node: NodeId, account: AccountId, issuer: String, revision: u64) -> Self {
        Self {
            node,
            account,
            issuer,
            revision,
        }
    }
}

/// 远程证明必须绑定单次挑战与当前工作负载。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Challenge {
    /// 持有者。
    pub owner: Assignment,
    /// 一次性随机挑战。
    pub nonce: [u8; 32],
    /// 认可度量策略摘要。
    pub expected: ArtifactDigest,
    /// 过期时刻。
    pub until: UnixMillis,
}

impl Challenge {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        owner: Assignment,
        nonce: [u8; 32],
        expected: ArtifactDigest,
        until: UnixMillis,
    ) -> Self {
        Self {
            owner,
            nonce,
            expected,
            until,
        }
    }
}

/// 证据强度不可互换。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Verdict {
    /// 已通过指明用途的校验，返回证明号。
    Verified(String),
    /// 当前设备或环境无法证明。
    Unsupported,
    /// 不符合验证策略。
    Rejected,
}

/// 每步引用前一步，经济事实与物理执行证明分开。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Evidence {
    /// 三类用量及估算标识。
    Usage(billing::model::UsageRecord),
    /// 原报价及来源。
    Price(billing::model::PriceLineage),
    /// 原冻结对应的复式分录。
    Settlement(Vec<billing::model::Entry>),
    /// 可信制品摘要。
    Artifact(ArtifactDigest),
}

/// 每个证明绑定租户、请求及原始冻结。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChainItem {
    /// 账户。
    pub account: AccountId,
    /// 原请求。
    pub request: RequestId,
    /// 原冻结。
    pub hold: billing::model::HoldId,
    /// 前序摘要，仅首条允许缺失。
    pub previous: Option<ArtifactDigest>,
    /// 核验材料。
    pub item: Evidence,
    /// 可信签名。
    pub proof: Envelope,
}

impl ChainItem {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        account: AccountId,
        request: RequestId,
        hold: billing::model::HoldId,
        previous: Option<ArtifactDigest>,
        item: Evidence,
        proof: Envelope,
    ) -> Self {
        Self {
            account,
            request,
            hold,
            previous,
            item,
            proof,
        }
    }
}

/// 对单一对象和操作的授权检查。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Access {
    /// 身份引用。
    pub actor: String,
    /// 账户边界。
    pub account: AccountId,
    /// 目标对象。
    pub resource: String,
    /// 操作。
    pub action: String,
    /// 可复核的原始授权。
    pub grant: String,
}

impl Access {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        actor: String,
        account: AccountId,
        resource: String,
        action: String,
        grant: String,
    ) -> Self {
        Self {
            actor,
            account,
            resource,
            action,
            grant,
        }
    }
}

/// 不可变审计事件。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AuditEntry {
    /// 实际操作人和权限。
    pub access: Access,
    /// 时间。
    pub at: UnixMillis,
    /// 脱敏结果码。
    pub outcome: String,
    /// 唯一事件号。
    pub event: String,
    /// 仅首事件可缺失。
    pub previous: Option<ArtifactDigest>,
}

impl AuditEntry {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(
        access: Access,
        at: UnixMillis,
        outcome: String,
        event: String,
        previous: Option<ArtifactDigest>,
    ) -> Self {
        Self {
            access,
            at,
            outcome,
            event,
            previous,
        }
    }
}

/// 保管在被审计系统以外。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Anchor {
    /// 最后序号。
    pub sequence: u64,
    /// 末条摘要。
    pub head: ArtifactDigest,
    /// 外部签名。
    pub proof: Envelope,
}

impl Anchor {
    /// 按参数原值构造记录。
    #[must_use]
    pub fn new(sequence: u64, head: ArtifactDigest, proof: Envelope) -> Self {
        Self {
            sequence,
            head,
            proof,
        }
    }
}
