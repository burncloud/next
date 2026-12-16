//! 交易凭证、实际成本和财务核对。商业准入依赖另行批准的策略。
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
