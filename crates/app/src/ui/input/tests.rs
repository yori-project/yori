use super::from_json::key_by_chord_name;
use super::*;
use crate::ui::locks::LockState;
use serde_json::{Value, json};
use yori_vt::KeyEncoder;

fn one(event: Value, platform: Platform) -> KeyPress {
    let [p] = from_json(&event, platform).unwrap().try_into().unwrap();
    p
}

fn encode(event: Value) -> Vec<u8> {
    let p = one(event, Platform::current());
    let mut keys = KeyEncoder::new().unwrap();
    keys.encode(&p.event(Platform::current(), OptionAsAlt::Off, false)).unwrap()
}

#[test]
fn every_physical_key_named_has_its_own_code_and_reads_back() {
    let mut seen = std::collections::HashSet::new();
    for c in [KeyCode::KeyA, KeyCode::Digit3, KeyCode::Backslash, KeyCode::AltRight, KeyCode::SuperLeft] {
        let k = vt_key(c);
        assert_ne!(k, Key::Unidentified, "{c:?}");
        assert!(seen.insert(k));
    }
    assert_eq!(key_by_code("KeyQ"), Some(Key::Q));
    assert_eq!(key_by_code("SuperRight"), Some(Key::MetaRight));
    assert_eq!(key_by_chord_name("["), Some(Key::BracketLeft));
    assert_eq!(key_by_chord_name("pagedown"), Some(Key::PageDown));
    assert_eq!(chord_name(Key::NumpadEnter), Some("enter"));
}

#[test]
fn text_ctrl_and_alt_keys_encode_as_a_terminal_sends_them() {
    assert_eq!(encode(json!({"type": "key", "key": "a"})), b"a");
    assert_eq!(encode(json!({"type": "key", "key": "shift-a"})), b"A");
    assert_eq!(encode(json!({"type": "key", "key": "ctrl-c"})), [3]);
    assert_eq!(encode(json!({"type": "key", "key": "enter"})), b"\r");
    assert_eq!(encode(json!({"type": "key", "key": "up"})), b"\x1b[A");
    assert_eq!(encode(json!({"type": "key", "key": "ctrl-["})), [0x1b]);
    assert_eq!(encode(json!({"type": "key", "key": "backspace"})), [0x7f]);
    #[cfg(not(target_os = "macos"))]
    assert_eq!(encode(json!({"type": "key", "key": "alt-b"})), b"\x1bb");
    // A layout's own character, and a dead key typing nothing.
    assert_eq!(encode(json!({"type": "key", "code": "KeyE", "text": "é"})), "é".as_bytes());
    assert_eq!(encode(json!({"type": "key", "code": "Quote", "dead": true})), b"");
    assert_eq!(encode(json!({"type": "key", "code": "KeyQ", "text": "@"})), b"@");
}

#[test]
fn shift_and_a_typing_option_are_consumed_only_when_they_changed_the_text() {
    let p = one(json!({"type": "key", "key": "shift-3", "text": "£"}), Platform::Other);
    assert_eq!(p.consumed(Platform::Other, OptionAsAlt::Off), Mods::SHIFT);
    let p = one(json!({"type": "key", "key": "shift-enter"}), Platform::Other);
    assert_eq!(p.consumed(Platform::Other, OptionAsAlt::Off), Mods::NONE);
    // UK Mac: Option+3 is `#`; with Option as Alt on its side it's Alt.
    let p = one(json!({"type": "key", "key": "alt-3", "text": "#"}), Platform::Mac);
    assert_eq!(p.consumed(Platform::Mac, OptionAsAlt::Off), Mods::ALT);
    assert_eq!(p.consumed(Platform::Mac, OptionAsAlt::Left), Mods::NONE);
    let right = one(json!({"type": "key", "key": "alt-3", "text": "#", "right": ["alt"]}), Platform::Mac);
    assert_eq!(right.mods.alt, Some(Side::Right));
    assert_eq!(right.consumed(Platform::Mac, OptionAsAlt::Left).alt, Some(Side::Right));
    // Off the Mac, Alt never types characters.
    let p = one(json!({"type": "key", "key": "alt-b", "text": "b"}), Platform::Other);
    assert_eq!(p.consumed(Platform::Other, OptionAsAlt::Off), Mods::NONE);
}

#[test]
fn input_keys_are_chords_on_each_platform() {
    let p = one(json!({"type": "key", "key": "cmd-d"}), Platform::Other);
    assert_eq!(p.chord_mods(), keymap::Mods { ctrl: true, shift: true, ..Default::default() });
    assert_eq!(p.text, "");
    assert_eq!(p.chord(Platform::Other), Some(Chord::parse("cmd-d", Platform::Other).unwrap()));
    let p = one(json!({"type": "key", "key": "cmd-d"}), Platform::Mac);
    assert!(p.chord_mods().logo);
    let presses = from_json(&json!({"type": "text", "text": "Hi\n"}), Platform::Mac).unwrap();
    assert_eq!(presses.len(), 3);
    assert_eq!(presses[0].mods, Mods::SHIFT);
    assert_eq!(presses[0].code, Key::H);
    assert_eq!(presses[2].code, Key::Enter);
    for bad in [
        json!({"type": "nope"}),
        json!({"type": "key"}),
        json!({"type": "key", "code": "KeyNope"}),
        json!({"type": "key", "key": "a", "action": "hold"}),
        json!({"type": "key", "key": "a", "right": ["hyper"]}),
    ] {
        assert!(from_json(&bad, Platform::Mac).is_err(), "{bad}");
    }
}

/// Ctrl+number as classic terminals send it: Ctrl+2 to Ctrl+8 are
/// NUL, ESC, FS, GS, RS, US and DEL; the others type their digit.
#[test]
fn ctrl_numbers_send_the_classic_bytes() {
    let expected: [&[u8]; 10] = [b"0", b"1", &[0], &[0x1b], &[0x1c], &[0x1d], &[0x1e], &[0x1f], &[0x7f], b"9"];
    for (n, bytes) in expected.iter().enumerate() {
        assert_eq!(encode(json!({"type": "key", "key": format!("ctrl-{n}")})), *bytes, "ctrl-{n}");
    }
    assert_eq!(encode(json!({"type": "key", "key": "ctrl-enter"})), b"\r");
    assert_eq!(encode(json!({"type": "key", "key": "ctrl-tab"})), b"\t");
    assert_eq!(encode(json!({"type": "key", "key": "ctrl-i"})), b"\t");
    assert_eq!(encode(json!({"type": "key", "key": "f5"})), b"\x1b[15~");
}

/// The lock keys reach the encoder: from the
/// platform through `ModifierState`, and through `input` as `locks`.
#[test]
fn the_locks_are_given_to_the_encoder() {
    let mut m = ModifierState::default();
    assert_eq!((m.mods().caps_lock, m.mods().num_lock), (false, false));
    m.locks = LockState { caps: true, num: true };
    assert!(m.mods().caps_lock && m.mods().num_lock);
    let p = one(json!({"type": "key", "key": "a", "text": "A", "locks": ["caps"]}), Platform::Other);
    assert!(p.mods.caps_lock && !p.mods.num_lock);
    let p = one(json!({"type": "key", "code": "Numpad1", "text": "1", "locks": ["num"]}), Platform::Other);
    assert!(p.mods.num_lock && p.code == Key::Numpad1);
    assert!(from_json(&json!({"type": "key", "key": "a", "locks": ["scroll"]}), Platform::Other).is_err());
}

/// A keypad key that types no character (Num Lock off) is its other
/// key, by its place; one that types its digit stays the digit.
#[test]
fn the_keypad_with_num_lock_off_is_its_other_keys() {
    assert_eq!(keypad_other_key(Key::Numpad1), Some(Key::NumpadEnd));
    assert_eq!(keypad_other_key(Key::Numpad5), Some(Key::NumpadBegin));
    assert_eq!(keypad_other_key(Key::Numpad8), Some(Key::NumpadUp));
    assert_eq!(keypad_other_key(Key::NumpadDecimal), Some(Key::NumpadDelete));
    assert_eq!(keypad_other_key(Key::NumpadAdd), None);
    assert_eq!(keypad_other_key(Key::Digit1), None);
    assert_eq!(key_by_code("NumpadEnd"), Some(Key::NumpadEnd));
    assert_eq!(encode(json!({"type": "key", "code": "NumpadEnd"})), b"\x1b[F");
    assert_eq!(encode(json!({"type": "key", "code": "Numpad1", "text": "1", "locks": ["num"]})), b"1");
}

/// Off the Mac, Super is no binding's (`cmd` is Ctrl+Shift there), and
/// a key with it held is the app's, as a ⌘ key is on the Mac.
#[test]
fn super_keys_are_the_apps_and_no_bindings_off_the_mac() {
    let p = one(json!({"type": "key", "key": "b", "super": true}), Platform::Other);
    assert_eq!(p.text, "", "Super types nothing");
    assert!(p.is_app_key());
    assert_eq!(p.chord(Platform::Other), None);
    let p = one(json!({"type": "key", "key": "cmd-d", "super": true}), Platform::Other);
    assert_eq!(p.chord(Platform::Other), None, "Super+Ctrl+Shift+D isn't cmd-d");
    let p = one(json!({"type": "key", "key": "cmd-d"}), Platform::Mac);
    assert!(p.is_app_key() && p.chord(Platform::Mac).is_some());
    // The Super key itself isn't kept: a program asking for every key hears it.
    let p = one(json!({"type": "key", "code": "SuperLeft", "super": true}), Platform::Other);
    assert!(!p.is_app_key());
    assert!(!one(json!({"type": "key", "key": "ctrl-b"}), Platform::Other).is_app_key());
}

/// A fling's many small scrolls in one display refresh send at most
/// the budget between them; the rest is dropped, and the next refresh
/// starts afresh.
#[test]
fn a_budget_gives_at_most_its_max_a_window_and_drops_the_rest() {
    let refresh = std::time::Duration::from_millis(16);
    let t0 = std::time::Instant::now();
    let mut b = Budget::default();
    let given: Vec<usize> = (0..8).map(|i| b.take(t0 + std::time::Duration::from_millis(i), refresh, 10, 3)).collect();
    assert_eq!(given, [3, 3, 3, 1, 0, 0, 0, 0]);
    assert_eq!(b.take(t0 + refresh, refresh, 10, 500), 10, "a new refresh, but still at most 10");
    assert_eq!(b.take(t0 + refresh * 2, refresh, 10, 2), 2, "nothing carried forward");
    assert_eq!(b.take(t0 + refresh * 2, refresh, 10, 0), 0);
}

#[test]
fn modifier_sides_come_from_the_modifier_keys_pressed() {
    let mut m = ModifierState::default();
    m.held.alt = true;
    assert_eq!(m.mods().alt, Some(Side::Left));
    m.pressed(Key::AltRight);
    assert_eq!(m.mods().alt, Some(Side::Right));
    m.pressed(Key::AltLeft);
    m.held.shift = true;
    m.pressed(Key::ShiftRight);
    assert_eq!(m.mods(), Mods { alt: Some(Side::Left), shift: Some(Side::Right), ..Mods::NONE });
}
