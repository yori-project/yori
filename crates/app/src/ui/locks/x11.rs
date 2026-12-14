//! X11 Caps Lock and Num Lock state on our own XKB connection.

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
