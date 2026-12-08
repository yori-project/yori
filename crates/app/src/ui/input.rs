//! Key presses, from winit or from the automation socket's `input`, in one
//! form that the window handles the same whichever it came from, ready for
//! libghostty-vt's key encoder (as changed for D21): the physical key, the
//! modifiers held with their sides, the text the layout typed, the key's
//! unshifted character, and whether it's part of a composition (a dead key).
//!
//! `input` events, one JSON object each:
//!
//! - `{"type": "key", "key": "cmd-d"}`: a key as `keys.toml` writes it
//!   (`cmd` is ⌘, or Ctrl+Shift). Optional: `"code"`, the physical key by
//!   its W3C name (`"KeyQ"`, `"Digit3"`, `"Backslash"`, `"AltRight"`) when
//!   it isn't the chord's; `"text"`, what the layout typed (by default
//!   the key's character, unless Ctrl or ⌘ is held); `"unshifted"`, the
//!   character it types with no modifiers; `"right": ["alt"]`, the
//!   modifiers held on the right; `"super": true`, the Super key held
//!   (off the Mac, where `cmd` isn't it); `"locks": ["caps", "num"]`,
//!   the lock keys on; `"dead": true`, a dead key (it types nothing yet);
//!   `"action"`: `"press"` (the default), `"repeat"` or `"release"`. A
//!   keypad key with Num Lock off is its other key's code: `NumpadEnd`,
//!   `NumpadUp`, `NumpadBegin`, `NumpadInsert`, `NumpadDelete` and so on.
//! - `{"type": "text", "text": "echo hi\n"}`: each character as a key
//!   press that types it (`\n` and `\r` are Enter).
//! - `{"type": "ime", "preedit": "にほ"}`, `{"type": "ime", "commit": "日本"}`:
//!   what an input method sends (composition shown, then text committed;
//!   an empty preedit ends a composition without committing).
//! - `{"type": "pointer", "action": "down" | "up" | "move" | "click" |
//!   "double-click" | "triple-click", "x": 10, "y": 20}`: the pointer, in
//!   window coordinates (logical pixels), with optional `"button"`
//!   (`"left"`, the default, `"middle"` or `"right"`) and `"mods"`
//!   (`["shift"]`; without it, those a `modifiers` event holds:
//!   `ui/automation_pointer.rs`).
//! - `{"type": "scroll", "x": 10, "y": 20, "rows": -3}`: the wheel or
//!   trackpad over the pane at `(x, y)`, by rows (up is negative), with
//!   optional `"mods": ["shift"]`.
//! - `{"type": "focus", "focused": true}`: the window gaining or losing the keyboard focus.

mod from_json;
mod modifiers;

use crate::model::keymap::{self, Chord, Platform};
use crate::model::settings::OptionAsAlt;
pub use from_json::from_json;
pub use modifiers::{Modifier, ModifierState, modifier_side};
use winit::keyboard::{KeyCode, PhysicalKey};
use yori_vt::{Key, KeyAction, Mods, Side};

/// One key event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    /// The physical key.
    pub code: Key,
    /// What the layout typed (empty for keys that type nothing), before
    /// Ctrl changed it.
    pub text: String,
    /// The character the key types with no modifiers, on this layout.
    pub unshifted: Option<char>,
    /// The modifiers held, with their sides.
    pub mods: Mods,
    /// Press, repeat or release.
    pub action: KeyAction,
    /// A dead key: the start of a composition, which types nothing yet.
    pub dead: bool,
}

/// Each physical key we name: winit's code, libghostty-vt's, its W3C
/// name, and the name a chord in `keys.toml` gives it.
macro_rules! keys {
    ($($winit:ident => $vt:ident, $chord:expr;)+) => {
        /// libghostty-vt's key for winit's physical key `code`.
        pub fn vt_key(code: KeyCode) -> Key {
            match code {
                $(KeyCode::$winit => Key::$vt,)+
                _ => Key::Unidentified,
            }
        }

        /// The key whose W3C `code` is `name` (`KeyQ`, `AltRight`), and
        /// the keypad's keys with Num Lock off (`NumpadEnd`).
        pub fn key_by_code(name: &str) -> Option<Key> {
            match name {
                $(stringify!($winit) => Some(Key::$vt),)+
                _ => KEYPAD_OTHER_KEYS.iter().find(|(n, _)| *n == name).map(|&(_, k)| k),
            }
        }

        /// The name a chord gives `key` (`d`, `[`, `enter`), when it has one.
        pub fn chord_name(key: Key) -> Option<&'static str> {
            match key {
                $(Key::$vt => $chord,)+
                _ => None,
            }
        }
    };
}

keys! {
    KeyA => A, Some("a"); KeyB => B, Some("b"); KeyC => C, Some("c"); KeyD => D, Some("d");
    KeyE => E, Some("e"); KeyF => F, Some("f"); KeyG => G, Some("g"); KeyH => H, Some("h");
    KeyI => I, Some("i"); KeyJ => J, Some("j"); KeyK => K, Some("k"); KeyL => L, Some("l");
    KeyM => M, Some("m"); KeyN => N, Some("n"); KeyO => O, Some("o"); KeyP => P, Some("p");
    KeyQ => Q, Some("q"); KeyR => R, Some("r"); KeyS => S, Some("s"); KeyT => T, Some("t");
    KeyU => U, Some("u"); KeyV => V, Some("v"); KeyW => W, Some("w"); KeyX => X, Some("x");
    KeyY => Y, Some("y"); KeyZ => Z, Some("z");
    Digit0 => Digit0, Some("0"); Digit1 => Digit1, Some("1"); Digit2 => Digit2, Some("2");
    Digit3 => Digit3, Some("3"); Digit4 => Digit4, Some("4"); Digit5 => Digit5, Some("5");
    Digit6 => Digit6, Some("6"); Digit7 => Digit7, Some("7"); Digit8 => Digit8, Some("8");
    Digit9 => Digit9, Some("9");
    BracketLeft => BracketLeft, Some("["); BracketRight => BracketRight, Some("]");
    Comma => Comma, Some(","); Period => Period, Some("."); Slash => Slash, Some("/");
    Semicolon => Semicolon, Some(";"); Quote => Quote, Some("'"); Minus => Minus, Some("-");
    Equal => Equal, Some("="); Backquote => Backquote, Some("`"); Backslash => Backslash, Some("\\");
    IntlBackslash => IntlBackslash, None; IntlRo => IntlRo, None; IntlYen => IntlYen, None;
    Enter => Enter, Some("enter"); Escape => Escape, Some("escape"); Tab => Tab, Some("tab");
    Space => Space, Some("space"); Backspace => Backspace, Some("backspace");
    Delete => Delete, Some("delete"); Insert => Insert, None;
    ArrowLeft => ArrowLeft, Some("left"); ArrowRight => ArrowRight, Some("right");
    ArrowUp => ArrowUp, Some("up"); ArrowDown => ArrowDown, Some("down");
    Home => Home, Some("home"); End => End, Some("end");
    PageUp => PageUp, Some("pageup"); PageDown => PageDown, Some("pagedown");
    F1 => F1, Some("f1"); F2 => F2, Some("f2"); F3 => F3, Some("f3"); F4 => F4, Some("f4");
    F5 => F5, Some("f5"); F6 => F6, Some("f6"); F7 => F7, Some("f7"); F8 => F8, Some("f8");
    F9 => F9, Some("f9"); F10 => F10, Some("f10"); F11 => F11, Some("f11"); F12 => F12, Some("f12");
    F13 => F13, None; F14 => F14, None; F15 => F15, None; F16 => F16, None;
    F17 => F17, None; F18 => F18, None; F19 => F19, None; F20 => F20, None;
    ShiftLeft => ShiftLeft, None; ShiftRight => ShiftRight, None;
    ControlLeft => ControlLeft, None; ControlRight => ControlRight, None;
    AltLeft => AltLeft, None; AltRight => AltRight, None;
    SuperLeft => MetaLeft, None; SuperRight => MetaRight, None;
    CapsLock => CapsLock, None; NumLock => NumLock, None; ContextMenu => ContextMenu, None;
    Numpad0 => Numpad0, None; Numpad1 => Numpad1, None; Numpad2 => Numpad2, None;
    Numpad3 => Numpad3, None; Numpad4 => Numpad4, None; Numpad5 => Numpad5, None;
    Numpad6 => Numpad6, None; Numpad7 => Numpad7, None; Numpad8 => Numpad8, None;
    Numpad9 => Numpad9, None; NumpadAdd => NumpadAdd, None; NumpadSubtract => NumpadSubtract, None;
    NumpadMultiply => NumpadMultiply, None; NumpadDivide => NumpadDivide, None;
    NumpadDecimal => NumpadDecimal, None; NumpadComma => NumpadComma, None;
    NumpadEqual => NumpadEqual, None; NumpadEnter => NumpadEnter, Some("enter");
    Convert => Convert, None; NonConvert => NonConvert, None; KanaMode => KanaMode, None;
    PrintScreen => PrintScreen, None; ScrollLock => ScrollLock, None; Pause => Pause, None;
}

/// The keypad's keys with Num Lock off, by their W3C-style names: what
/// each digit key (and the decimal point) is then, by its place.
const KEYPAD_OTHER_KEYS: &[(&str, Key)] = &[
    ("NumpadHome", Key::NumpadHome),
    ("NumpadUp", Key::NumpadUp),
    ("NumpadPageUp", Key::NumpadPageUp),
    ("NumpadLeft", Key::NumpadLeft),
    ("NumpadBegin", Key::NumpadBegin),
    ("NumpadRight", Key::NumpadRight),
    ("NumpadEnd", Key::NumpadEnd),
    ("NumpadDown", Key::NumpadDown),
    ("NumpadPageDown", Key::NumpadPageDown),
    ("NumpadInsert", Key::NumpadInsert),
    ("NumpadDelete", Key::NumpadDelete),
];

/// The other key a keypad digit (or decimal point) key is while it types
/// no character (Num Lock off): 7 Home, 8 Up, 9 PageUp, 4 Left, 5 Begin,
/// 6 Right, 1 End, 2 Down, 3 PageDown, 0 Insert, `.` Delete, the same on
/// every layout. `None` for every other key.
pub fn keypad_other_key(code: Key) -> Option<Key> {
    Some(match code {
        Key::Numpad7 => Key::NumpadHome,
        Key::Numpad8 => Key::NumpadUp,
        Key::Numpad9 => Key::NumpadPageUp,
        Key::Numpad4 => Key::NumpadLeft,
        Key::Numpad5 => Key::NumpadBegin,
        Key::Numpad6 => Key::NumpadRight,
        Key::Numpad1 => Key::NumpadEnd,
        Key::Numpad2 => Key::NumpadDown,
        Key::Numpad3 => Key::NumpadPageDown,
        Key::Numpad0 => Key::NumpadInsert,
        Key::NumpadDecimal => Key::NumpadDelete,
        _ => return None,
    })
}

/// At most so many of something a time window (alternate scroll's cursor
/// keys a display refresh): what's asked for past that is refused, not
/// kept for later.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Budget {
    /// When the current window began, and how many it has given.
    window: Option<(std::time::Instant, usize)>,
}

impl Budget {
    /// How many of `want` may go at `now`, at most `max` each `window`;
    /// those are counted as gone.
    pub fn take(&mut self, now: std::time::Instant, window: std::time::Duration, max: usize, want: usize) -> usize {
        let (start, used) = match self.window {
            Some((start, used)) if now.saturating_duration_since(start) < window => (start, used),
            _ => (now, 0),
        };
        let given = want.min(max.saturating_sub(used));
        self.window = Some((start, used + given));
        given
    }
}

impl KeyPress {
    /// The name chords give its key, if any.
    pub fn chord_key(&self) -> Option<&'static str> {
        chord_name(self.code)
    }

    /// The modifiers as chords see them (sides don't matter).
    pub fn chord_mods(&self) -> keymap::Mods {
        keymap::Mods {
            ctrl: self.mods.ctrl.is_some(),
            shift: self.mods.shift.is_some(),
            alt: self.mods.alt.is_some(),
            logo: self.mods.super_.is_some(),
        }
    }

    /// The chord it makes on `platform`, for keys that have a chord name.
    /// None with Super held off the Mac: no binding uses it there (`cmd` is
    /// Ctrl+Shift), so Super+Ctrl+Shift+D is never ⌘D's command.
    pub fn chord(&self, platform: Platform) -> Option<Chord> {
        if platform == Platform::Other && self.mods.super_.is_some() {
            return None;
        }
        self.chord_key().map(|key| Chord::from_press(self.chord_mods(), key, platform))
    }

    /// Whether ⌘ (the Mac) or Super (elsewhere) is held with a key that
    /// isn't a modifier: such a key is the app's, bound or not, and never
    /// reaches the program.
    pub fn is_app_key(&self) -> bool {
        self.mods.super_.is_some() && modifier_side(self.code).is_none()
    }

    /// The modifiers the layout used up to type [`KeyPress::text`]: Shift
    /// when it changed what the key types (`A`, `£`), and on the Mac an
    /// Option that types characters (`#` on a UK layout) when it did.
    /// The encoder doesn't report them again.
    pub fn consumed(&self, platform: Platform, option_as_alt: OptionAsAlt) -> Mods {
        let mut chars = self.text.chars();
        let typed = chars.next().filter(|c| !c.is_control() && chars.next().is_none());
        let changed = matches!((typed, self.unshifted), (Some(t), Some(u)) if t != u);
        let mut consumed = Mods::NONE;
        if changed {
            consumed.shift = self.mods.shift;
            if platform == Platform::Mac && self.mods.alt.is_some_and(|side| !option_is_alt(option_as_alt, side)) {
                consumed.alt = self.mods.alt;
            }
        }
        consumed
    }

    /// As libghostty-vt's encoder takes it, with `composing` set while an
    /// input method composes (its keys send nothing).
    pub fn event(&self, platform: Platform, option_as_alt: OptionAsAlt, composing: bool) -> yori_vt::KeyEvent<'_> {
        yori_vt::KeyEvent {
            action: self.action,
            key: self.code,
            mods: self.mods,
            consumed: self.consumed(platform, option_as_alt),
            text: &self.text,
            unshifted: self.unshifted,
            composing: composing || self.dead,
        }
    }
}

/// Whether the Option key on `side` is Alt with `setting`.
fn option_is_alt(setting: OptionAsAlt, side: Side) -> bool {
    match setting {
        OptionAsAlt::Off => false,
        OptionAsAlt::Left => side == Side::Left,
        OptionAsAlt::Right => side == Side::Right,
        OptionAsAlt::Both => true,
    }
}

/// The encoder's setting for `option_as_alt`.
pub fn vt_option_as_alt(setting: OptionAsAlt) -> yori_vt::OptionAsAlt {
    match setting {
        OptionAsAlt::Off => yori_vt::OptionAsAlt::Off,
        OptionAsAlt::Left => yori_vt::OptionAsAlt::Left,
        OptionAsAlt::Right => yori_vt::OptionAsAlt::Right,
        OptionAsAlt::Both => yori_vt::OptionAsAlt::Both,
    }
}

/// A press from winit's key event, with `mods` held.
pub fn from_winit(event: &winit::event::KeyEvent, mods: Mods) -> KeyPress {
    use winit::event::ElementState;
    use winit::keyboard::Key as Logical;
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement as _;
    let code = match event.physical_key {
        PhysicalKey::Code(code) => vt_key(code),
        PhysicalKey::Unidentified(_) => Key::Unidentified,
    };
    let unshifted = match event.key_without_modifiers() {
        Logical::Character(s) => {
            let mut chars = s.chars();
            chars.next().filter(|_| chars.next().is_none())
        }
        Logical::Named(winit::keyboard::NamedKey::Space) => Some(' '),
        _ => None,
    };
    let action = match (event.state, event.repeat) {
        (ElementState::Released, _) => KeyAction::Release,
        (ElementState::Pressed, true) => KeyAction::Repeat,
        (ElementState::Pressed, false) => KeyAction::Press,
    };
    // A keypad key that types no character (Num Lock off, or Shift
    // reversing it) is its other key: End for 1, and so on.
    let code = match (&event.logical_key, keypad_other_key(code)) {
        (Logical::Character(_), _) | (_, None) => code,
        (_, Some(other)) => other,
    };
    KeyPress {
        code,
        // Not affected by Ctrl, as the encoder wants (`c` for Ctrl+C).
        text: event.text.as_ref().map(|t| t.to_string()).unwrap_or_default(),
        unshifted,
        mods,
        action,
        dead: matches!(event.logical_key, Logical::Dead(_)),
    }
}

#[cfg(test)]
mod tests;
