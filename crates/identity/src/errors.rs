/// 发 key、吊销或禁用被拒绝的原因。
///
/// `AccountUnavailable`：账户不存在，或当前不能给这个账户发 key。
/// `UnknownKey`：没有这个 `KeyId`。
/// `AlreadyInactive`：这把 key 已经吊销或已经禁用，不能再吊销，也不能再禁用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyLifecycleRejection {
    /// 账户不存在或当前不能给该账户发 key。
    AccountUnavailable,
    /// 没有对应的 `KeyId`。
    UnknownKey,
    /// 该 key 已经吊销或禁用，不能再次停用。
    AlreadyInactive,
}

/// 发 key、吊销或禁用的失败。`Rejected` 是业务拒绝，`Storage` 是存储失败，`E` 由实现定义。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeyLifecycleError<E> {
    /// 业务拒绝。
    Rejected(KeyLifecycleRejection),
    /// 底层存储失败。
    Storage(E),
}
