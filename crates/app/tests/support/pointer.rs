//! A pointer of the smoke checks' own on their headless Wayland
//! compositor (the input matrix's pointer cases): a virtual
//! pointer (`zwlr_virtual_pointer_v1`) moved to absolute positions on the
//! compositor's output, so the app reads it through winit's Wayland
//! backend as it would a mouse. Only ever on a check's own compositor,
//! one of those `just app-smoke wayland` started.

use std::os::unix::net::UnixStream;
use std::path::Path;
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

/// Linux's code for the left button (`BTN_LEFT`).
pub const LEFT: u32 = 0x110;

#[derive(Default)]
struct Globals {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<ZwlrVirtualPointerManagerV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for Globals {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            match interface.as_str() {
                "wl_seat" if state.seat.is_none() => state.seat = Some(registry.bind(name, version.min(7), qh, ())),
                "zwlr_virtual_pointer_manager_v1" => state.manager = Some(registry.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Globals {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for Globals {
    fn event(
        _: &mut Self,
        _: &ZwlrVirtualPointerManagerV1,
        _: <ZwlrVirtualPointerManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrVirtualPointerV1, ()> for Globals {
    fn event(
        _: &mut Self,
        _: &ZwlrVirtualPointerV1,
        _: <ZwlrVirtualPointerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// A virtual pointer on a check's compositor, over an output of
/// `extent` pixels.
pub struct Pointer {
    conn: Connection,
    queue: EventQueue<Globals>,
    globals: Globals,
    pointer: ZwlrVirtualPointerV1,
    extent: (u32, u32),
    time: u32,
}

impl Pointer {
    /// A pointer on the compositor at Wayland socket `socket` (a
    /// check's own), over an output `extent` pixels big. The error says
    /// why there's none.
    pub fn new(socket: &Path, extent: (u32, u32)) -> Result<Pointer, String> {
        let stream = UnixStream::connect(socket)
            .map_err(|e| format!("reaching the check's compositor at {}: {e}", socket.display()))?;
        let conn = Connection::from_socket(stream).map_err(|e| format!("talking Wayland: {e}"))?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());
        let mut globals = Globals::default();
        queue.roundtrip(&mut globals).map_err(|e| format!("listing globals: {e}"))?;
        let (Some(seat), Some(manager)) = (globals.seat.clone(), globals.manager.clone()) else {
            return Err("the compositor has no seat or no virtual pointers".into());
        };
        let pointer = manager.create_virtual_pointer(Some(&seat), &qh, ());
        Ok(Pointer { conn, queue, globals, pointer, extent, time: 1 })
    }

    fn tick(&mut self) -> u32 {
        self.time += 10;
        self.time
    }

    /// Move to `(x, y)` on the output.
    pub fn move_to(&mut self, x: f64, y: f64) -> Result<(), String> {
        let t = self.tick();
        let (w, h) = self.extent;
        self.pointer.motion_absolute(
            t,
            x.clamp(0.0, f64::from(w - 1)) as u32,
            y.clamp(0.0, f64::from(h - 1)) as u32,
            w,
            h,
        );
        self.pointer.frame();
        self.flush()
    }

    /// Press or release `button`.
    pub fn button(&mut self, button: u32, pressed: bool) -> Result<(), String> {
        let t = self.tick();
        let state = if pressed {
            wayland_client::protocol::wl_pointer::ButtonState::Pressed
        } else {
            wayland_client::protocol::wl_pointer::ButtonState::Released
        };
        self.pointer.button(t, button, state);
        self.pointer.frame();
        self.flush()
    }

    /// Click `button` at `(x, y)`, `times` times in a row.
    pub fn click(&mut self, x: f64, y: f64, button: u32, times: u32) -> Result<(), String> {
        self.move_to(x, y)?;
        for i in 0..times {
            // Clicks a hand's interval apart (a double click is about a
            // tenth of a second): the compositor drops a press that comes
            // straight after a release from a virtual pointer.
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            self.button(button, true)?;
            self.button(button, false)?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        self.queue.roundtrip(&mut self.globals).map(|_| ()).map_err(|e| format!("moving the pointer: {e}"))?;
        self.conn.flush().map_err(|e| format!("moving the pointer: {e}"))
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        self.pointer.destroy();
        let _ = self.conn.flush();
    }
}
