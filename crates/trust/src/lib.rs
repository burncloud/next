//! 身份、计量与结算的可核验证据。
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
