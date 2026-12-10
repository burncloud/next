//! 发 key、吊销、禁用在 `ports::KeyLifecycle`。

/// 身份与密钥错误定义模块。
pub mod errors;
/// 身份领域事件定义模块。
pub mod events;
/// 密钥、限额与主体等身份模型定义模块。
pub mod model;
/// 鉴权、限流、密钥生命周期与客户类型端口契约模块。
pub mod ports;
