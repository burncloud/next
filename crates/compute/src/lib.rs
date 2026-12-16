//! 节点资源观测、维护与按代次调度。
#![forbid(unsafe_code)]
#![deny(warnings, missing_docs)]

/// 可识别的失败原因。
pub mod errors;
/// 领域事件。
pub mod events;
/// 输入与结果。
pub mod model;
/// 对外端口。
pub mod ports;
