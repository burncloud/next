use crate::model::UnixMillis;

/// 获取当前 UTC 时刻的时钟端口。
pub trait Clock {
    /// 返回的时刻是 UTC。
    fn now(&self) -> UnixMillis;
}
