//! The modifier keys held, each with its side, as the window sees them
//! pressed and released. Its own module as the state kept between key
//! events, apart from turning one event into a press.

use crate::model::keymap;
use crate::ui::locks::LockState;
use yori_vt::{Key, Mods, Side};

/// Which modifier a modifier key is, and its side: the app keeps its own
/// record of sides from these presses, since winit doesn't say on every
/// platform.
pub fn modifier_side(code: Key) -> Option<(Modifier, Side)> {
    Some(match code {
        Key::ShiftLeft => (Modifier::Shift, Side::Left),
        Key::ShiftRight => (Modifier::Shift, Side::Right),
        Key::ControlLeft => (Modifier::Ctrl, Side::Left),
        Key::ControlRight => (Modifier::Ctrl, Side::Right),
        Key::AltLeft => (Modifier::Alt, Side::Left),
        Key::AltRight => (Modifier::Alt, Side::Right),
        Key::MetaLeft => (Modifier::Super, Side::Left),
        Key::MetaRight => (Modifier::Super, Side::Right),
        _ => return None,
    })
}

/// One of the four modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    /// Shift.
    Shift,
    /// Ctrl.
    Ctrl,
    /// Alt, or Option on the Mac.
    Alt,
    /// ⌘, or the Windows key.
    Super,
}

/// The sides last pressed of each modifier, which are held now, and the
/// lock keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModifierState {
    /// Held now (from the OS's modifier state).
    pub held: keymap::Mods,
    /// Caps Lock and Num Lock (from the platform: `locks.rs`).
    pub locks: LockState,
    sides: [Side; 4],
}

impl ModifierState {
    /// A modifier key went down: remember its side.
    pub fn pressed(&mut self, code: Key) {
        if let Some((m, side)) = modifier_side(code) {
            self.sides[m as usize] = side;
        }
    }

    /// The OS said which side of `m` is held.
    pub fn set_side(&mut self, m: Modifier, side: Side) {
        self.sides[m as usize] = side;
    }

    /// The modifiers held, with their sides, and the locks, as the
    /// encoder takes them.
    pub fn mods(&self) -> Mods {
        let side = |held: bool, m: Modifier| held.then_some(self.sides[m as usize]);
        Mods {
            shift: side(self.held.shift, Modifier::Shift),
            ctrl: side(self.held.ctrl, Modifier::Ctrl),
            alt: side(self.held.alt, Modifier::Alt),
            super_: side(self.held.logo, Modifier::Super),
            caps_lock: self.locks.caps,
            num_lock: self.locks.num,
        }
    }
}
