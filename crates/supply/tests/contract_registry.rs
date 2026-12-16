//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use kernel::model::*;
use supply::errors::SupplyError;
use supply::model::*;

use supply::ports::Registry;

pub fn bind_supplier<P: Registry>(port: &P, record: Supplier) {
    fn check(_: impl core::future::Future<Output = Result<u64, SupplyError>> + Send) {}
    check(port.supplier(record));
}

pub fn bind_platform<P: Registry>(port: &P, record: Platform) {
    fn check(_: impl core::future::Future<Output = Result<u64, SupplyError>> + Send) {}
    check(port.platform(record));
}

pub fn bind_channel<P: Registry>(port: &P, config: RouteConfig) {
    fn check(_: impl core::future::Future<Output = Result<u64, SupplyError>> + Send) {}
    check(port.channel(config));
}

pub fn bind_rotate<P: Registry>(port: &P, channel: ChannelId, expected: u64, new_ref: String) {
    fn check(_: impl core::future::Future<Output = Result<u64, SupplyError>> + Send) {}
    check(port.rotate(channel, expected, new_ref));
}

pub fn bind_availability<P: Registry>(port: &P, channel: ChannelId, at: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Availability, SupplyError>> + Send) {}
    check(port.availability(channel, at));
}
use supply::ports::Discovery;

pub fn bind_discover<P: Discovery>(port: &P, channel: ChannelId) {
    fn check(_: impl core::future::Future<Output = Result<Snapshot, SupplyError>> + Send) {}
    check(port.discover(channel));
}

pub fn bind_publish<P: Discovery>(port: &P, snapshot: Snapshot, at: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<CatalogChange, SupplyError>> + Send) {}
    check(port.publish(snapshot, at));
}

pub fn bind_mapping<P: Discovery>(port: &P, channel: ChannelId, model: ModelId) {
    fn check(_: impl core::future::Future<Output = Result<ModelRoute, SupplyError>> + Send) {}
    check(port.mapping(channel, model));
}
use supply::ports::CapacityControl;

pub fn bind_capacity<P: CapacityControl>(port: &P, channel: ChannelId) {
    fn check(_: impl core::future::Future<Output = Result<Capacity, SupplyError>> + Send) {}
    check(port.capacity(channel));
}

pub fn bind_reserve<P: CapacityControl>(port: &P, intent: Reservation) {
    fn check(_: impl core::future::Future<Output = Result<Reservation, SupplyError>> + Send) {}
    check(port.reserve(intent));
}

pub fn bind_finish_attempt<P: CapacityControl>(
    port: &P,
    reservation: Reservation,
    outcome: CapacityResult,
) {
    fn check(_: impl core::future::Future<Output = Result<Capacity, SupplyError>> + Send) {}
    check(port.finish_attempt(reservation, outcome));
}

#[test]
fn unknown_is_not_spare_capacity() {
    assert_ne!(Availability::Available, Availability::Unknown);
    assert_ne!(CapacityResult::Unused, CapacityResult::Unknown);
    assert_ne!(SupplyError::Incomplete, SupplyError::Exhausted);
}
