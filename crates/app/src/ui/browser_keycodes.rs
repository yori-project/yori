//! Mapping from `yori_vt::Key` to Windows VK codes, macOS Carbon virtual
//! keycodes (`kVK_*`), Linux X11 keycodes (`evdev + 8`), and CEF key flags.
//!
//! Chromium on macOS derives `KeyboardEvent.code` exclusively from
//! `cef_key_event_t.native_key_code` (`kVK_*`). Leaving `native_key_code` as `0`
//! makes every key report `KeyboardEvent.code = "KeyA"`, which breaks remote
//! desktop viewers (TailRemote) and apps that read physical key codes.

use crate::model::keymap::Platform;
use yori_vt::Key;

/// CEF `EVENTFLAG_CAPS_LOCK_ON` (1 << 0).
pub(super) const EVENTFLAG_CAPS_LOCK_ON: u32 = 1 << 0;
/// CEF `EVENTFLAG_NUM_LOCK_ON` (1 << 8).
pub(super) const EVENTFLAG_NUM_LOCK_ON: u32 = 1 << 8;
/// CEF `EVENTFLAG_IS_KEY_PAD` (1 << 9).
pub(super) const EVENTFLAG_IS_KEY_PAD: u32 = 1 << 9;
/// CEF `EVENTFLAG_IS_LEFT` (1 << 10).
pub(super) const EVENTFLAG_IS_LEFT: u32 = 1 << 10;
/// CEF `EVENTFLAG_IS_RIGHT` (1 << 11).
pub(super) const EVENTFLAG_IS_RIGHT: u32 = 1 << 11;
/// CEF `EVENTFLAG_IS_REPEAT` (1 << 13).
pub(super) const EVENTFLAG_IS_REPEAT: u32 = 1 << 13;

/// Resolved CEF keycodes and location flags for one physical key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CefKeyCodes {
    /// Windows virtual-key code (`VK_*`).
    pub(super) vk: i32,
    /// Platform native keycode (macOS Carbon `kVK_*` or Linux X11 `evdev + 8`).
    pub(super) native: i32,
    /// Extra `cef_event_flags_t` bits (`IS_LEFT` / `IS_RIGHT` / `IS_KEY_PAD`).
    pub(super) flags: u32,
    /// macOS Cocoa character code for non-printing keys (prevents CEF macOS
    /// from reclassifying zero-char key events as `NSEventTypeFlagsChanged`).
    pub(super) mac_char: u32,
}

/// Look up CEF keycodes for `key` on `platform`.
pub(super) fn lookup(key: Key, platform: Platform) -> CefKeyCodes {
    let (vk, mac, linux, flags) = entry(key);
    let (native, mac_char) = match platform {
        Platform::Mac => (mac, mac_non_printing_char(key)),
        Platform::Other => (linux, 0),
    };
    CefKeyCodes { vk, native, flags, mac_char }
}

const KEY_TABLE: &[(Key, i32, i32, i32, u32)] = &[
    // Letters (macOS kVK_ANSI_*, Linux X11 evdev+8)
    (Key::A, 0x41, 0x00, 38, 0),
    (Key::B, 0x42, 0x0B, 56, 0),
    (Key::C, 0x43, 0x08, 54, 0),
    (Key::D, 0x44, 0x02, 40, 0),
    (Key::E, 0x45, 0x0E, 26, 0),
    (Key::F, 0x46, 0x03, 41, 0),
    (Key::G, 0x47, 0x05, 42, 0),
    (Key::H, 0x48, 0x04, 43, 0),
    (Key::I, 0x49, 0x22, 31, 0),
    (Key::J, 0x4A, 0x26, 44, 0),
    (Key::K, 0x4B, 0x28, 45, 0),
    (Key::L, 0x4C, 0x25, 46, 0),
    (Key::M, 0x4D, 0x2E, 58, 0),
    (Key::N, 0x4E, 0x2D, 57, 0),
    (Key::O, 0x4F, 0x1F, 32, 0),
    (Key::P, 0x50, 0x23, 33, 0),
    (Key::Q, 0x51, 0x0C, 24, 0),
    (Key::R, 0x52, 0x0F, 27, 0),
    (Key::S, 0x53, 0x01, 39, 0),
    (Key::T, 0x54, 0x11, 28, 0),
    (Key::U, 0x55, 0x20, 30, 0),
    (Key::V, 0x56, 0x09, 55, 0),
    (Key::W, 0x57, 0x0D, 25, 0),
    (Key::X, 0x58, 0x07, 53, 0),
    (Key::Y, 0x59, 0x10, 29, 0),
    (Key::Z, 0x5A, 0x06, 52, 0),
    // Digits
    (Key::Digit0, 0x30, 0x1D, 19, 0),
    (Key::Digit1, 0x31, 0x12, 10, 0),
    (Key::Digit2, 0x32, 0x13, 11, 0),
    (Key::Digit3, 0x33, 0x14, 12, 0),
    (Key::Digit4, 0x34, 0x15, 13, 0),
    (Key::Digit5, 0x35, 0x17, 14, 0),
    (Key::Digit6, 0x36, 0x16, 15, 0),
    (Key::Digit7, 0x37, 0x1A, 16, 0),
    (Key::Digit8, 0x38, 0x1C, 17, 0),
    (Key::Digit9, 0x39, 0x19, 18, 0),
    // Punctuation
    (Key::Minus, 0xBD, 0x1B, 20, 0),
    (Key::Equal, 0xBB, 0x18, 21, 0),
    (Key::BracketLeft, 0xDB, 0x21, 34, 0),
    (Key::BracketRight, 0xDD, 0x1E, 35, 0),
    (Key::Backslash, 0xDC, 0x2A, 51, 0),
    (Key::Semicolon, 0xBA, 0x29, 47, 0),
    (Key::Quote, 0xDE, 0x27, 48, 0),
    (Key::Backquote, 0xC0, 0x32, 49, 0),
    (Key::Comma, 0xBC, 0x2B, 59, 0),
    (Key::Period, 0xBE, 0x2F, 60, 0),
    (Key::Slash, 0xBF, 0x2C, 61, 0),
    (Key::IntlBackslash, 0xE2, 0x0A, 94, 0),
    (Key::IntlRo, 0xC1, 0x5E, 97, 0),
    (Key::IntlYen, 0xDC, 0x5D, 132, 0),
    // Editing & navigation
    (Key::Backspace, 0x08, 0x33, 22, 0),
    (Key::Tab, 0x09, 0x30, 23, 0),
    (Key::Enter, 0x0D, 0x24, 36, 0),
    (Key::Escape, 0x1B, 0x35, 9, 0),
    (Key::Space, 0x20, 0x31, 65, 0),
    (Key::PageUp, 0x21, 0x74, 112, 0),
    (Key::PageDown, 0x22, 0x79, 117, 0),
    (Key::End, 0x23, 0x77, 115, 0),
    (Key::Home, 0x24, 0x73, 110, 0),
    (Key::ArrowLeft, 0x25, 0x7B, 113, 0),
    (Key::ArrowUp, 0x26, 0x7E, 111, 0),
    (Key::ArrowRight, 0x27, 0x7C, 114, 0),
    (Key::ArrowDown, 0x28, 0x7D, 116, 0),
    (Key::Insert, 0x2D, 0x72, 118, 0),
    (Key::Delete, 0x2E, 0x75, 119, 0),
    // Function keys
    (Key::F1, 0x70, 0x7A, 67, 0),
    (Key::F2, 0x71, 0x78, 68, 0),
    (Key::F3, 0x72, 0x63, 69, 0),
    (Key::F4, 0x73, 0x76, 70, 0),
    (Key::F5, 0x74, 0x60, 71, 0),
    (Key::F6, 0x75, 0x61, 72, 0),
    (Key::F7, 0x76, 0x62, 73, 0),
    (Key::F8, 0x77, 0x64, 74, 0),
    (Key::F9, 0x78, 0x65, 75, 0),
    (Key::F10, 0x79, 0x6D, 76, 0),
    (Key::F11, 0x7A, 0x67, 95, 0),
    (Key::F12, 0x7B, 0x6F, 96, 0),
    (Key::F13, 0x7C, 0x69, 191, 0),
    (Key::F14, 0x7D, 0x6B, 192, 0),
    (Key::F15, 0x7E, 0x71, 193, 0),
    (Key::F16, 0x7F, 0x6A, 194, 0),
    (Key::F17, 0x80, 0x40, 195, 0),
    (Key::F18, 0x81, 0x4F, 196, 0),
    (Key::F19, 0x82, 0x50, 197, 0),
    (Key::F20, 0x83, 0x5A, 198, 0),
    // Modifiers, locks, and system keys
    (Key::ShiftLeft, 0x10, 0x38, 50, EVENTFLAG_IS_LEFT),
    (Key::ShiftRight, 0x10, 0x3C, 62, EVENTFLAG_IS_RIGHT),
    (Key::ControlLeft, 0x11, 0x3B, 37, EVENTFLAG_IS_LEFT),
    (Key::ControlRight, 0x11, 0x3E, 105, EVENTFLAG_IS_RIGHT),
    (Key::AltLeft, 0x12, 0x3A, 64, EVENTFLAG_IS_LEFT),
    (Key::AltRight, 0x12, 0x3D, 108, EVENTFLAG_IS_RIGHT),
    (Key::MetaLeft, 0x5B, 0x37, 133, EVENTFLAG_IS_LEFT),
    (Key::MetaRight, 0x5C, 0x36, 134, EVENTFLAG_IS_RIGHT),
    (Key::CapsLock, 0x14, 0x39, 66, 0),
    (Key::NumLock, 0x90, 0x47, 77, 0),
    (Key::PrintScreen, 0x2C, 0x69, 107, 0),
    (Key::ScrollLock, 0x91, 0x6B, 78, 0),
    (Key::Pause, 0x13, 0x71, 127, 0),
    (Key::ContextMenu, 0x5D, 0x6E, 135, 0),
    // Numpad (Num Lock on)
    (Key::Numpad0, 0x60, 0x52, 90, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad1, 0x61, 0x53, 87, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad2, 0x62, 0x54, 88, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad3, 0x63, 0x55, 89, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad4, 0x64, 0x56, 83, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad5, 0x65, 0x57, 84, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad6, 0x66, 0x58, 85, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad7, 0x67, 0x59, 79, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad8, 0x68, 0x5B, 80, EVENTFLAG_IS_KEY_PAD),
    (Key::Numpad9, 0x69, 0x5C, 81, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadMultiply, 0x6A, 0x43, 63, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadAdd, 0x6B, 0x45, 86, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadComma, 0x6C, 0x5F, 129, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadSubtract, 0x6D, 0x4E, 82, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadDecimal, 0x6E, 0x41, 91, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadDivide, 0x6F, 0x4B, 106, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadEnter, 0x0D, 0x4C, 104, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadEqual, 0xBB, 0x51, 125, EVENTFLAG_IS_KEY_PAD),
    // Numpad (Num Lock off)
    (Key::NumpadHome, 0x24, 0x59, 79, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadUp, 0x26, 0x5B, 80, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadPageUp, 0x21, 0x5C, 81, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadLeft, 0x25, 0x56, 83, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadBegin, 0x0C, 0x57, 84, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadRight, 0x27, 0x58, 85, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadEnd, 0x23, 0x53, 87, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadDown, 0x28, 0x54, 88, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadPageDown, 0x22, 0x55, 89, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadInsert, 0x2D, 0x52, 90, EVENTFLAG_IS_KEY_PAD),
    (Key::NumpadDelete, 0x2E, 0x41, 91, EVENTFLAG_IS_KEY_PAD),
];

/// Standard Cocoa `NSFunctionKey` / control character codes for macOS non-printing keys.
const MAC_CHAR_TABLE: &[(Key, u32)] = &[
    (Key::Backspace, 0x7F),
    (Key::Tab, 0x09),
    (Key::Enter, 0x0D),
    (Key::NumpadEnter, 0x0D),
    (Key::Escape, 0x1B),
    (Key::Space, 0x20),
    (Key::ArrowUp, 0xF700),
    (Key::NumpadUp, 0xF700),
    (Key::ArrowDown, 0xF701),
    (Key::NumpadDown, 0xF701),
    (Key::ArrowLeft, 0xF702),
    (Key::NumpadLeft, 0xF702),
    (Key::ArrowRight, 0xF703),
    (Key::NumpadRight, 0xF703),
    (Key::F1, 0xF704),
    (Key::F2, 0xF705),
    (Key::F3, 0xF706),
    (Key::F4, 0xF707),
    (Key::F5, 0xF708),
    (Key::F6, 0xF709),
    (Key::F7, 0xF70A),
    (Key::F8, 0xF70B),
    (Key::F9, 0xF70C),
    (Key::F10, 0xF70D),
    (Key::F11, 0xF70E),
    (Key::F12, 0xF70F),
    (Key::F13, 0xF710),
    (Key::F14, 0xF711),
    (Key::F15, 0xF712),
    (Key::F16, 0xF713),
    (Key::F17, 0xF714),
    (Key::F18, 0xF715),
    (Key::F19, 0xF716),
    (Key::F20, 0xF717),
    (Key::Insert, 0xF727),
    (Key::NumpadInsert, 0xF727),
    (Key::Delete, 0xF728),
    (Key::NumpadDelete, 0xF728),
    (Key::Home, 0xF729),
    (Key::NumpadHome, 0xF729),
    (Key::End, 0xF72B),
    (Key::NumpadEnd, 0xF72B),
    (Key::PageUp, 0xF72C),
    (Key::NumpadPageUp, 0xF72C),
    (Key::PageDown, 0xF72D),
    (Key::NumpadPageDown, 0xF72D),
];

fn mac_non_printing_char(key: Key) -> u32 {
    MAC_CHAR_TABLE.iter().find(|&&(k, _)| k == key).map_or(0, |&(_, ch)| ch)
}

fn entry(key: Key) -> (i32, i32, i32, u32) {
    KEY_TABLE
        .iter()
        .find(|&&(k, ..)| k == key)
        .map(|&(_, vk, mac, linux, flags)| (vk, mac, linux, flags))
        .unwrap_or((0, 0xFF, 0, 0))
}

/// Compute CEF `(character, unmodified_character)` for a key event.
///
/// Per `cef_types.h`, `unmodified_character` keeps Shift applied while ignoring
/// Ctrl/Alt/Super, and falls back to macOS Cocoa function character codes so
/// non-printing keys are never reclassified as `NSEventTypeFlagsChanged`.
pub(super) fn resolve_key_chars(press: &super::input::KeyPress, mac_char: u32) -> (u32, u32) {
    let text_unit = press.text.encode_utf16().next().map(u32::from);
    let unshifted = press.unshifted.map(|c| c as u32).unwrap_or(0);
    let shift_only_text =
        press.mods.ctrl.is_none() && press.mods.alt.is_none() && press.mods.super_.is_none() && text_unit.is_some();
    let unmodified = if shift_only_text {
        text_unit.unwrap_or(0)
    } else if unshifted != 0 {
        unshifted
    } else {
        mac_char
    };
    let primary = text_unit.unwrap_or(unmodified);
    (primary, unmodified)
}

/// Pack keyboard modifiers and lock-key bits into a `cef_event_flags_t` bitmask.
pub(super) fn cef_key_modifiers(press: &super::input::KeyPress) -> u32 {
    let mut locks = 0u32;
    if press.mods.caps_lock {
        locks |= EVENTFLAG_CAPS_LOCK_ON;
    }
    if press.mods.num_lock {
        locks |= EVENTFLAG_NUM_LOCK_ON;
    }
    super::browser_input::pack_cef_modifiers(
        press.mods.shift.is_some(),
        press.mods.ctrl.is_some(),
        press.mods.alt.is_some(),
        press.mods.super_.is_some(),
        locks,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn key_table_has_no_duplicate_keys() {
        let mut seen = HashSet::new();
        for &(k, ..) in KEY_TABLE {
            assert!(seen.insert(k), "duplicate key {k:?} in KEY_TABLE");
        }
    }

    #[test]
    fn maps_distinct_macos_and_linux_native_keycodes_and_mac_function_chars() {
        assert_eq!(lookup(Key::A, Platform::Mac), CefKeyCodes { vk: 0x41, native: 0x00, flags: 0, mac_char: 0 });
        assert_eq!(lookup(Key::H, Platform::Mac), CefKeyCodes { vk: 0x48, native: 0x04, flags: 0, mac_char: 0 });
        assert_eq!(lookup(Key::Enter, Platform::Mac), CefKeyCodes { vk: 0x0D, native: 0x24, flags: 0, mac_char: 0x0D });
        assert_eq!(
            lookup(Key::Backspace, Platform::Mac),
            CefKeyCodes { vk: 0x08, native: 0x33, flags: 0, mac_char: 0x7F }
        );
        assert_eq!(
            lookup(Key::ArrowUp, Platform::Mac),
            CefKeyCodes { vk: 0x26, native: 0x7E, flags: 0, mac_char: 0xF700 }
        );
        assert_eq!(
            lookup(Key::NumpadUp, Platform::Mac),
            CefKeyCodes { vk: 0x26, native: 0x5B, flags: EVENTFLAG_IS_KEY_PAD, mac_char: 0xF700 }
        );
        assert_eq!(
            lookup(Key::ShiftRight, Platform::Mac),
            CefKeyCodes { vk: 0x10, native: 0x3C, flags: EVENTFLAG_IS_RIGHT, mac_char: 0 }
        );
        assert_eq!(lookup(Key::H, Platform::Other), CefKeyCodes { vk: 0x48, native: 43, flags: 0, mac_char: 0 });
        assert_eq!(lookup(Key::ArrowUp, Platform::Other).mac_char, 0);
    }

    #[test]
    fn resolve_key_chars_preserves_shift_and_mac_function_keys() {
        use super::super::input::KeyPress;
        let shifted = KeyPress {
            code: Key::A,
            text: "A".into(),
            unshifted: Some('a'),
            mods: yori_vt::Mods::SHIFT,
            action: yori_vt::KeyAction::Press,
            dead: false,
        };
        assert_eq!(resolve_key_chars(&shifted, 0), (u32::from('A'), u32::from('A')));

        let arrow = KeyPress {
            code: Key::ArrowUp,
            text: String::new(),
            unshifted: None,
            mods: yori_vt::Mods::NONE,
            action: yori_vt::KeyAction::Press,
            dead: false,
        };
        let kc = lookup(Key::ArrowUp, Platform::Mac);
        assert_eq!(resolve_key_chars(&arrow, kc.mac_char), (0xF700, 0xF700));
    }

    #[test]
    fn cef_key_modifiers_forward_caps_and_num_lock() {
        use super::super::input::KeyPress;
        let press = KeyPress {
            code: Key::A,
            text: "A".into(),
            unshifted: Some('a'),
            mods: yori_vt::Mods { caps_lock: true, num_lock: true, ..yori_vt::Mods::NONE },
            action: yori_vt::KeyAction::Press,
            dead: false,
        };
        let bits = cef_key_modifiers(&press);
        assert_ne!(bits & EVENTFLAG_CAPS_LOCK_ON, 0);
        assert_ne!(bits & EVENTFLAG_NUM_LOCK_ON, 0);
    }
}
