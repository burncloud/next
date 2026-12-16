//! 固定制品、部署和引擎生命周期。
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
