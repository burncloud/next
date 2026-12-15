//! 逐个绑定参数和返回 Future 的类型，编译时核对端口。
use kernel::model::*;
use runtime::errors::LifecycleError;
use runtime::model::*;

use runtime::ports::TaskControl;

pub fn bind_ready<P: TaskControl>(port: &P) {
    fn check(_: impl core::future::Future<Output = Result<bool, LifecycleError>> + Send) {}
    check(port.ready());
}

pub fn bind_counts<P: TaskControl>(port: &P) {
    fn check(_: impl core::future::Future<Output = Result<TaskCounts, LifecycleError>> + Send) {}
    check(port.counts());
}

pub fn bind_close<P: TaskControl>(port: &P, writer: Writer) {
    fn check(_: impl core::future::Future<Output = Result<TaskCounts, LifecycleError>> + Send) {}
    check(port.close(writer));
}

pub fn bind_drain<P: TaskControl>(port: &P, writer: Writer, deadline: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<DrainResult, LifecycleError>> + Send) {}
    check(port.drain(writer, deadline));
}
use runtime::ports::Recovery;

pub fn bind_take_over<P: Recovery>(port: &P, instance: String, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Writer, LifecycleError>> + Send) {}
    check(port.take_over(instance, now));
}

pub fn bind_persist<P: Recovery>(port: &P, writer: Writer, record: Handoff) {
    fn check(_: impl core::future::Future<Output = Result<(), LifecycleError>> + Send) {}
    check(port.persist(writer, record));
}

pub fn bind_restore<P: Recovery>(port: &P, writer: Writer) {
    fn check(_: impl core::future::Future<Output = Result<Vec<Handoff>, LifecycleError>> + Send) {}
    check(port.restore(writer));
}

pub fn bind_retry_charge<P: Recovery>(port: &P, writer: Writer, record: Handoff) {
    fn check(_: impl core::future::Future<Output = Result<Terminal, LifecycleError>> + Send) {}
    check(port.retry_charge(writer, record));
}

pub fn bind_retry_release<P: Recovery>(port: &P, writer: Writer, record: Handoff) {
    fn check(_: impl core::future::Future<Output = Result<Terminal, LifecycleError>> + Send) {}
    check(port.retry_release(writer, record));
}

pub fn bind_scan<P: Recovery>(port: &P, writer: Writer, now: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<Vec<Handoff>, LifecycleError>> + Send) {}
    check(port.scan(writer, now));
}
use runtime::ports::ReliableReport;

pub fn bind_log<P: ReliableReport>(port: &P, event: Diagnostic) {
    fn check(_: impl core::future::Future<Output = Result<(), LifecycleError>> + Send) {}
    check(port.log(event));
}

pub fn bind_commit<P: ReliableReport>(port: &P, event: Diagnostic, deadline: UnixMillis) {
    fn check(_: impl core::future::Future<Output = Result<String, LifecycleError>> + Send) {}
    check(port.commit(event, deadline));
}

pub fn bind_alert<P: ReliableReport>(port: &P, event: Diagnostic) {
    fn check(_: impl core::future::Future<Output = Result<String, LifecycleError>> + Send) {}
    check(port.alert(event));
}

#[test]
fn pending_cannot_be_mistaken_for_zero_or_release() {
    assert_ne!(Terminal::Pending, Terminal::Released);
    assert_ne!(
        Terminal::Settled(Money {
            currency: Currency::Usd,
            minor_units: 0
        }),
        Terminal::Released
    );
    assert_ne!(AdmissionState::Stopped, AdmissionState::Draining);
}

pub fn bind_begin<P: runtime::ports::AdmissionControl>(
    port: &P,
    writer: Writer,
    principal: identity::model::Principal,
    request: RequestId,
) {
    fn check(
        _: impl core::future::Future<Output = Result<AdmissionTicket, LifecycleError>> + Send,
    ) {
    }
    check(port.begin(writer, principal, request));
}
pub fn bind_transfer<P: runtime::ports::AdmissionControl>(
    port: &P,
    ticket: AdmissionTicket,
    exit: AdmissionExit,
) {
    fn check(_: impl core::future::Future<Output = Result<TaskCounts, LifecycleError>> + Send) {}
    check(port.transfer(ticket, exit));
}
