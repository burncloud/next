#![forbid(unsafe_code)]
#![deny(warnings)]
//! 网关请求编排、异常事件与挂起冻结对账的运行时契约。

/// 网关拒绝与对账错误定义模块。
pub mod errors;
/// 网关编排告警与审计事件定义模块。
pub mod events;
/// 网关响应、对账报价与挂起冻结模型定义模块。
pub mod model;
/// 网关入口、后台调度、价格源、上报与对账端口契约模块。
pub mod ports;
