use super::{EventLoopState, X11Source, XConnection};
use calloop::ping::Ping;
use calloop::EventLoop;
use std::os::unix::io::{AsRawFd, BorrowedFd};

pub(super) fn create(connection: &XConnection) -> (EventLoop<'static, EventLoopState>, Ping) {
    let event_loop = EventLoop::try_new().expect("Failed to initialize the event loop");
    let source = X11Source::new(
        unsafe { BorrowedFd::borrow_raw(connection.xcb_connection().as_raw_fd()) },
        calloop::Interest::READ,
        calloop::Mode::Level,
    );
    event_loop
        .handle()
        .insert_source(source, |readiness, _, state: &mut EventLoopState| {
            state.x11_readiness = readiness;
            Ok(calloop::PostAction::Continue)
        })
        .expect("Failed to register the X11 event dispatcher");
    let (waker, source) = calloop::ping::make_ping().expect("Failed to create event loop waker");
    event_loop.handle().insert_source(source, |_, _, _| {}).expect("Failed to register the event loop waker source");
    (event_loop, waker)
}
