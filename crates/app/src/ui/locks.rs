//! Caps Lock and Num Lock, read from each platform: winit's modifier state
//! doesn't carry the locks, and the key encoder needs them, for the progressive
//! keyboard protocol's lock bits and for the keypad, which types digits while
//! Num Lock is on even in application mode (mode 1035, on by default). One
//! backend per platform, here and nowhere else (engineering standards: one
//! module per concern).
//!
//! - **X11:** a connection of our own to the window's display, asking XKB
//!   for its state once and then for every change to its locked modifiers
//!   (StateNotify), read without waiting before each key. Connecting and
//!   the first answers happen on a thread of their own: the window never
//!   waits on the X server (the locks are off until they've come).
//! - **Wayland:** a keyboard of our own on the window's own connection
//!   (its events come to the focused client's every keyboard), whose
//!   `modifiers` events carry the compositor's XKB state, read from its own
//!   queue before each key.
//! - **macOS:** the key event's own modifier flags (Caps Lock); a Mac has
//!   no Num Lock, so its keypad follows the program's keypad mode.
//!
//! Where the locks can't be read, both are off, as before.
//!
//! In XKB's state Caps Lock is the `Lock` modifier and Num Lock is `Mod2`
//! (libxkbcommon's `XKB_MOD_NAME_CAPS` and `XKB_MOD_NAME_NUM`): bits 1 and
//! 4 of a modifier mask, the same in the X protocol and on Wayland.

/// Whether each lock is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LockState {
    /// Caps Lock.
    pub caps: bool,
    /// Num Lock.
    pub num: bool,
}

impl LockState {
    /// From XKB's locked modifiers.
    pub fn from_locked_mods(mask: u32) -> LockState {
        LockState { caps: mask & XKB_LOCK != 0, num: mask & XKB_MOD2 != 0 }
    }
}

/// XKB's `Lock` modifier: Caps Lock.
const XKB_LOCK: u32 = 1 << 1;
/// XKB's `Mod2` modifier: Num Lock.
const XKB_MOD2: u32 = 1 << 4;

/// The lock keys of the display the window is on.
pub struct Locks {
    backend: Backend,
}

impl Locks {
    /// The locks of `window`'s display. Never fails or waits: where they
    /// can't be read, they're off, and the reason is written to the log
    /// once.
    pub fn open(window: &winit::window::Window) -> Locks {
        let backend = Backend::open(window).unwrap_or_else(|why| {
            eprintln!("yori-app: Caps Lock and Num Lock can't be read: {why}");
            Backend::None
        });
        Locks { backend }
    }

    /// Whether each lock is on now, from everything the platform has said
    /// so far. Never waits. A backend that fails is dropped, said once in
    /// the log, and the locks are off from then on.
    pub fn now(&mut self) -> LockState {
        match self.backend.now() {
            Ok(locks) => locks,
            Err(why) => {
                eprintln!("yori-app: Caps Lock and Num Lock can't be read any more: {why}");
                self.backend = Backend::None;
                LockState::default()
            }
        }
    }
}

enum Backend {
    /// The X server's answers to our first questions, on a thread of
    /// their own, so the window never waits for them.
    #[cfg(all(unix, not(target_os = "macos")))]
    X11Opening(x11::Opening),
    // Boxed: its connection's buffers are most of it.
    #[cfg(all(unix, not(target_os = "macos")))]
    X11(Box<x11::X11>),
    #[cfg(all(unix, not(target_os = "macos")))]
    Wayland(wayland::Wayland),
    #[cfg(target_os = "macos")]
    Mac,
    None,
}

impl Backend {
    #[cfg(all(unix, not(target_os = "macos")))]
    fn open(window: &winit::window::Window) -> Result<Backend, String> {
        use winit::raw_window_handle::{HasDisplayHandle as _, RawDisplayHandle};
        let handle = window.display_handle().map_err(|e| e.to_string())?;
        match handle.as_raw() {
            RawDisplayHandle::Wayland(h) => {
                // SAFETY: winit's own display, which lives as long as its
                // event loop; the app drops its `Locks` before that ends
                // (`exiting`).
                unsafe { wayland::Wayland::open(h.display.as_ptr().cast()) }.map(Backend::Wayland)
            }
            RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_) => x11::Opening::start().map(Backend::X11Opening),
            _ => Ok(Backend::None),
        }
    }

    #[cfg(target_os = "macos")]
    fn open(_window: &winit::window::Window) -> Result<Backend, String> {
        Ok(Backend::Mac)
    }

    #[cfg(not(unix))]
    fn open(_window: &winit::window::Window) -> Result<Backend, String> {
        Ok(Backend::None)
    }

    fn now(&mut self) -> Result<LockState, String> {
        #[cfg(all(unix, not(target_os = "macos")))]
        if let Backend::X11Opening(opening) = self {
            match opening.ready()? {
                Some(x) => *self = Backend::X11(Box::new(x)),
                None => return Ok(LockState::default()),
            }
        }
        match self {
            #[cfg(all(unix, not(target_os = "macos")))]
            Backend::X11Opening(_) => Ok(LockState::default()),
            #[cfg(all(unix, not(target_os = "macos")))]
            Backend::X11(x) => x.now(),
            #[cfg(all(unix, not(target_os = "macos")))]
            Backend::Wayland(w) => w.now(),
            #[cfg(target_os = "macos")]
            Backend::Mac => Ok(mac::now()),
            Backend::None => Ok(LockState::default()),
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod x11 {
    use super::LockState;
    use std::sync::mpsc;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::Event;
    use x11rb::protocol::xkb::{self, ConnectionExt as _};
    use x11rb::rust_connection::RustConnection;

    /// Our own connection to the window's X server (`DISPLAY`, as winit's).
    pub struct X11 {
        conn: RustConnection,
        locks: LockState,
    }

    /// [`X11::open`] on a thread of its own: connecting and its two
    /// answers wait on the X server, which the window never does. The
    /// thread ends with the answers, or when the connection fails (at the
    /// latest when the X server goes, as winit's own connection does).
    pub struct Opening {
        opened: mpsc::Receiver<Result<X11, String>>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Opening {
        /// Start connecting.
        pub fn start() -> Result<Opening, String> {
            let (tx, opened) = mpsc::sync_channel(1);
            let thread = std::thread::Builder::new()
                .name("yori-app-locks".into())
                .spawn(move || {
                    let _ = tx.send(X11::open());
                })
                .map_err(|e| format!("starting its thread: {e}"))?;
            Ok(Opening { opened, thread: Some(thread) })
        }

        /// The connection, once open; `None` while it isn't yet.
        pub fn ready(&mut self) -> Result<Option<X11>, String> {
            match self.opened.try_recv() {
                Ok(opened) => {
                    if let Some(t) = self.thread.take() {
                        // It has sent its result: it ends at once.
                        let _ = t.join();
                    }
                    opened.map(Some)
                }
                Err(mpsc::TryRecvError::Empty) => Ok(None),
                Err(mpsc::TryRecvError::Disconnected) => Err("its thread ended without an answer".into()),
            }
        }
    }

    impl Drop for Opening {
        fn drop(&mut self) {
            // Joined only once it's done: an X server that never answers
            // mustn't hold up quitting (the thread ends with the process).
            if let Some(t) = self.thread.take()
                && t.is_finished()
            {
                let _ = t.join();
            }
        }
    }

    impl X11 {
        /// Connect, ask for XKB's state and for each change to its locks.
        fn open() -> Result<X11, String> {
            let (conn, _) = x11rb::connect(None).map_err(|e| format!("connecting to the X server: {e}"))?;
            let err = |e: &dyn std::fmt::Display| format!("asking the X server's keyboard: {e}");
            let ext = conn.xkb_use_extension(1, 0).map_err(|e| err(&e))?.reply().map_err(|e| err(&e))?;
            if !ext.supported {
                return Err("the X server has no XKB".into());
            }
            let keyboard = xkb::ID::USE_CORE_KBD.into();
            // Only when the locked modifiers change, not every Shift.
            let details = xkb::SelectEventsAux::new().state_notify(xkb::SelectEventsAuxStateNotify {
                affect_state: xkb::StatePart::MODIFIER_LOCK,
                state_details: xkb::StatePart::MODIFIER_LOCK,
            });
            conn.xkb_select_events(
                keyboard,
                xkb::EventType::from(0u16),
                xkb::EventType::from(0u16),
                xkb::MapPart::from(0u16),
                xkb::MapPart::from(0u16),
                &details,
            )
            .map_err(|e| err(&e))?;
            let state = conn.xkb_get_state(keyboard).map_err(|e| err(&e))?.reply().map_err(|e| err(&e))?;
            Ok(X11 { conn, locks: LockState::from_locked_mods(u32::from(state.locked_mods)) })
        }

        /// The changes the server has sent since, without waiting. An error
        /// means the connection is gone.
        pub fn now(&mut self) -> Result<LockState, String> {
            loop {
                match self.conn.poll_for_event() {
                    Ok(Some(Event::XkbStateNotify(e))) => {
                        self.locks = LockState::from_locked_mods(u32::from(e.locked_mods));
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => return Ok(self.locks),
                    Err(e) => return Err(format!("the X server's connection: {e}")),
                }
            }
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod wayland {
    use super::LockState;
    use wayland_client::backend::Backend;
    use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat};
    use wayland_client::{Connection, Dispatch, EventQueue, Proxy as _, QueueHandle, WEnum};

    /// A keyboard of our own on the window's connection, in an event
    /// queue of its own, so winit's own queue never sees its events.
    pub struct Wayland {
        conn: Connection,
        queue: EventQueue<State>,
        state: State,
    }

    #[derive(Default)]
    struct State {
        seat: Option<wl_seat::WlSeat>,
        keyboard: Option<wl_keyboard::WlKeyboard>,
        locks: LockState,
    }

    impl Wayland {
        /// Our keyboard on `display`: the seat is bound once the registry
        /// names it, its keyboard asked for then; nothing here waits.
        ///
        /// # Safety
        ///
        /// `display` is a live `wl_display` that outlives the result.
        pub unsafe fn open(display: *mut std::ffi::c_void) -> Result<Wayland, String> {
            // SAFETY: the caller's promise.
            let backend = unsafe { Backend::from_foreign_display(display.cast()) };
            let conn = Connection::from_backend(backend);
            let queue = conn.new_event_queue::<State>();
            conn.display().get_registry(&queue.handle(), ());
            conn.flush().map_err(|e| format!("asking the compositor for the keyboard: {e}"))?;
            Ok(Wayland { conn, queue, state: State::default() })
        }

        /// What the compositor has said since, read from our queue (winit
        /// reads the connection, and puts our events there), without
        /// waiting. An error means the connection can't be used any more.
        pub fn now(&mut self) -> Result<LockState, String> {
            self.queue.dispatch_pending(&mut self.state).map_err(|e| format!("the compositor's connection: {e}"))?;
            // Requests made while dispatching (binding the seat, asking for
            // its keyboard) go out now, not at winit's next flush.
            let _ = self.conn.flush();
            Ok(self.state.locks)
        }
    }

    impl Drop for Wayland {
        fn drop(&mut self) {
            if let Some(k) = self.state.keyboard.take()
                && k.version() >= 3
            {
                k.release();
            }
            if let Some(s) = self.state.seat.take()
                && s.version() >= 5
            {
                s.release();
            }
            let _ = self.conn.flush();
        }
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(
            state: &mut State,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<State>,
        ) {
            // The first seat: the one winit's window uses on every compositor we know.
            if let wl_registry::Event::Global { name, interface, version } = event
                && interface == "wl_seat"
                && state.seat.is_none()
            {
                state.seat = Some(registry.bind(name, version.min(5), qh, ()));
            }
        }
    }

    impl Dispatch<wl_seat::WlSeat, ()> for State {
        fn event(
            state: &mut State,
            seat: &wl_seat::WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<State>,
        ) {
            if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(caps) } = event {
                let has = caps.contains(wl_seat::Capability::Keyboard);
                match (has, state.keyboard.take()) {
                    (true, None) => state.keyboard = Some(seat.get_keyboard(qh, ())),
                    (true, kept) => state.keyboard = kept,
                    (false, Some(k)) => {
                        if k.version() >= 3 {
                            k.release();
                        }
                        state.locks = LockState::default();
                    }
                    (false, None) => {}
                }
            }
        }
    }

    impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
        fn event(
            state: &mut State,
            _: &wl_keyboard::WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<State>,
        ) {
            // The keymap's fd is closed as the event is dropped; the
            // indices of Lock and Mod2 are XKB's own, in every keymap.
            if let wl_keyboard::Event::Modifiers { mods_locked, .. } = event {
                state.locks = LockState::from_locked_mods(mods_locked);
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::LockState;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags};

    /// Caps Lock from the event being handled (the key's own), else the
    /// keyboard's flags now. The Mac has no Num Lock.
    pub fn now() -> LockState {
        let flags = MainThreadMarker::new()
            .and_then(|mtm| NSApplication::sharedApplication(mtm).currentEvent())
            .map_or_else(NSEvent::modifierFlags_class, |e| e.modifierFlags());
        LockState { caps: flags.contains(NSEventModifierFlags::CapsLock), num: false }
    }
}

#[cfg(test)]
mod tests;
