//! A keyboard of the smoke checks' own on their headless Wayland
//! compositor: a virtual keyboard (the compositor's
//! `zwp_virtual_keyboard_v1`) given a real layout's keymap, so the app
//! reads its keys through winit's Wayland backend and libxkbcommon exactly
//! as it would a person's keyboard with that layout. Keys go to the window
//! the compositor has focused, which in the checks is the app's: each
//! check on Wayland has a compositor of its own, so its layout and locks
//! are only its own.
//!
//! Only ever on a compositor `just app-smoke wayland` started: the socket
//! is the check's own (`YORI_SMOKE_WAYLAND` and `YORI_SMOKE_RUNTIME` name
//! one for each slot).

use std::io::Write as _;
use std::os::fd::AsFd as _;
use std::os::unix::net::UnixStream;
use std::path::Path;
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1, zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

/// libxkbcommon's text keymap format.
const XKB_V1: u32 = 1;

/// The real modifier masks of a keymap compiled from xkeyboard-config's
/// `complete` compatibility map, as X11 numbers them.
pub const SHIFT: u32 = 0x01;
/// Control.
pub const CONTROL: u32 = 0x04;
/// Mod1: Alt.
pub const ALT: u32 = 0x08;
/// Mod5: AltGr's level 3 on European layouts.
pub const LEVEL3: u32 = 0x80;
/// Lock: Caps Lock, when locked.
pub const LOCK: u32 = 0x02;
/// Mod2: Num Lock, when locked.
pub const MOD2: u32 = 0x10;

/// Linux input event codes (`linux/input-event-codes.h`) of the keys the
/// checks press.
pub mod code {
    #![allow(missing_docs)]
    pub const ESC: u32 = 1;
    pub const DIGIT_2: u32 = 3;
    pub const DIGIT_3: u32 = 4;
    pub const DIGIT_8: u32 = 9;
    pub const I: u32 = 23;
    pub const O: u32 = 24;
    pub const ENTER: u32 = 28;
    pub const A: u32 = 30;
    pub const D: u32 = 32;
    pub const F: u32 = 33;
    pub const H: u32 = 35;
    pub const Z: u32 = 44;
    pub const M: u32 = 50;
    pub const SPACE: u32 = 57;
    pub const BRACKET_LEFT: u32 = 26;
    pub const Q: u32 = 16;
    pub const E: u32 = 18;
    pub const U: u32 = 22;
    pub const C: u32 = 46;
    pub const V: u32 = 47;
    pub const B: u32 = 48;
    pub const N: u32 = 49;
    pub const APOSTROPHE: u32 = 40;
    pub const GRAVE: u32 = 41;
    pub const BACKSLASH: u32 = 43;
    pub const LEFT_SHIFT: u32 = 42;
    pub const LEFT_CTRL: u32 = 29;
    pub const LEFT_ALT: u32 = 56;
    pub const RIGHT_ALT: u32 = 100;
    pub const KP_1: u32 = 79;
    pub const KP_ADD: u32 = 78;
}

#[derive(Default)]
struct Globals {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<ZwpVirtualKeyboardManagerV1>,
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
                "zwp_virtual_keyboard_manager_v1" => state.manager = Some(registry.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Globals {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for Globals {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardManagerV1,
        _: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for Globals {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardV1,
        _: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// A virtual keyboard on a check's compositor.
pub struct Keyboard {
    conn: Connection,
    queue: EventQueue<Globals>,
    globals: Globals,
    keyboard: ZwpVirtualKeyboardV1,
    time: u32,
    /// The locked modifiers (Caps Lock, Num Lock), kept through every tap.
    locked: u32,
}

impl Keyboard {
    /// A keyboard on the compositor at Wayland socket `socket` (a check's
    /// own), with layout `layout` (an xkeyboard-config symbols name, such
    /// as `de` or `us(intl)`), its keymap written under `dir`. The error
    /// says why there's none (no compositor there, or one without virtual
    /// keyboards).
    pub fn new(socket: &Path, dir: &Path, layout: &str) -> Result<Keyboard, String> {
        let stream = UnixStream::connect(socket)
            .map_err(|e| format!("reaching the check's compositor at {}: {e}", socket.display()))?;
        let conn = Connection::from_socket(stream).map_err(|e| format!("talking Wayland: {e}"))?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());
        let mut globals = Globals::default();
        queue.roundtrip(&mut globals).map_err(|e| format!("listing globals: {e}"))?;
        let (Some(seat), Some(manager)) = (globals.seat.clone(), globals.manager.clone()) else {
            return Err("the compositor has no seat or no virtual keyboards".into());
        };
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
        let mut kb = Keyboard { conn, queue, globals, keyboard, time: 1, locked: 0 };
        kb.set_layout(dir, layout)?;
        Ok(kb)
    }

    /// Switch to layout `layout`: a keymap that includes it from
    /// xkeyboard-config, which libxkbcommon resolves on the app's side.
    pub fn set_layout(&mut self, dir: &Path, layout: &str) -> Result<(), String> {
        let text = format!(
            "xkb_keymap {{\n  xkb_keycodes {{ include \"evdev+aliases(qwerty)\" }};\n  \
             xkb_types {{ include \"complete\" }};\n  xkb_compat {{ include \"complete\" }};\n  \
             xkb_symbols {{ include \"pc+{layout}+inet(evdev)\" }};\n}};\n"
        );
        let path = dir.join(format!("keymap-{}.xkb", layout.replace(['(', ')'], "-")));
        let mut file = std::fs::File::create(&path).map_err(|e| format!("writing the keymap: {e}"))?;
        file.write_all(text.as_bytes()).and_then(|()| file.write_all(&[0])).map_err(|e| format!("{e}"))?;
        let file = std::fs::File::open(&path).map_err(|e| format!("reading the keymap: {e}"))?;
        self.keyboard.keymap(XKB_V1, file.as_fd(), text.len() as u32 + 1);
        self.flush()
    }

    /// Press and release key `code`, with modifier keys `holding` held
    /// down around it and their masks `mods` in effect.
    pub fn tap(&mut self, holding: &[u32], mods: u32, code: u32) -> Result<(), String> {
        for &m in holding {
            self.key(m, true);
        }
        if mods != 0 {
            self.keyboard.modifiers(mods, 0, self.locked, 0);
        }
        self.key(code, true);
        self.key(code, false);
        if mods != 0 {
            self.keyboard.modifiers(0, 0, self.locked, 0);
        }
        for &m in holding.iter().rev() {
            self.key(m, false);
        }
        self.flush()
    }

    /// Press (or release) modifier key `code`, its mask `mods` in effect
    /// while it's down (Shift held around a click).
    pub fn hold(&mut self, code: u32, mods: u32, pressed: bool) -> Result<(), String> {
        self.key(code, pressed);
        self.keyboard.modifiers(if pressed { mods } else { 0 }, 0, self.locked, 0);
        self.flush()
    }

    /// Lock the modifiers `locked` (`LOCK`, `MOD2`; 0 for none), as the
    /// compositor would after a press of Caps Lock or Num Lock.
    pub fn set_locked(&mut self, locked: u32) -> Result<(), String> {
        self.locked = locked;
        self.keyboard.modifiers(0, 0, locked, 0);
        self.flush()
    }

    fn key(&mut self, code: u32, pressed: bool) {
        self.time += 10;
        self.keyboard.key(self.time, code, u32::from(pressed));
    }

    fn flush(&mut self) -> Result<(), String> {
        self.queue.roundtrip(&mut self.globals).map(|_| ()).map_err(|e| format!("sending keys: {e}"))?;
        self.conn.flush().map_err(|e| format!("sending keys: {e}"))
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        self.keyboard.destroy();
        let _ = self.conn.flush();
    }
}
