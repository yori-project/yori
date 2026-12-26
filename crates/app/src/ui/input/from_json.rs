//! Key presses from the automation socket's `input` events of type `key`
//! and `text`: a chord as `keys.toml` writes it, or text typed on a US
//! layout. Its own module as the socket's way in, apart from winit's.

use super::{KeyPress, chord_name, key_by_code};
use crate::language::Languages;
use crate::model::keymap::{self, Chord, Platform};
use serde_json::Value;
use yori_vt::{Key, KeyAction, Mods, Side};

/// The presses an `input` event of type `key` or `text` makes, for `platform`.
pub fn from_json(event: &Value, platform: Platform) -> Result<Vec<KeyPress>, String> {
    match event["type"].as_str() {
        Some("key") => key_from_json(event, platform).map(|p| vec![p]),
        Some("text") => {
            let Some(text) = event["text"].as_str() else { return Err("a text event needs `text`".into()) };
            Ok(text.chars().map(typing).collect())
        }
        other => Err(format!("no input event of type {other:?}")),
    }
}

/// A key press that types `c` on a US layout.
fn typing(c: char) -> KeyPress {
    let (code, text, shift) = match c {
        '\n' | '\r' => (Key::Enter, "\r".to_string(), false),
        '\t' => (Key::Tab, "\t".to_string(), false),
        ' ' => (Key::Space, " ".to_string(), false),
        c => {
            let lower = c.to_ascii_lowercase();
            let code = if lower.is_ascii_alphanumeric() || "[],./;'-=`\\".contains(lower) {
                key_by_chord_name(&lower.to_string()).unwrap_or(Key::Unidentified)
            } else {
                Key::Unidentified
            };
            (code, c.to_string(), c.is_ascii_uppercase())
        }
    };
    KeyPress {
        code,
        unshifted: chord_name(code).filter(|n| n.chars().count() == 1).and_then(|n| n.chars().next()),
        text,
        mods: if shift { Mods::SHIFT } else { Mods::NONE },
        action: KeyAction::Press,
        dead: false,
    }
}

/// The key a chord names `name`.
pub(super) fn key_by_chord_name(name: &str) -> Option<Key> {
    const ALL: &[&str] = &[
        "KeyA",
        "KeyB",
        "KeyC",
        "KeyD",
        "KeyE",
        "KeyF",
        "KeyG",
        "KeyH",
        "KeyI",
        "KeyJ",
        "KeyK",
        "KeyL",
        "KeyM",
        "KeyN",
        "KeyO",
        "KeyP",
        "KeyQ",
        "KeyR",
        "KeyS",
        "KeyT",
        "KeyU",
        "KeyV",
        "KeyW",
        "KeyX",
        "KeyY",
        "KeyZ",
        "Digit0",
        "Digit1",
        "Digit2",
        "Digit3",
        "Digit4",
        "Digit5",
        "Digit6",
        "Digit7",
        "Digit8",
        "Digit9",
        "BracketLeft",
        "BracketRight",
        "Comma",
        "Period",
        "Slash",
        "Semicolon",
        "Quote",
        "Minus",
        "Equal",
        "Backquote",
        "Backslash",
        "Enter",
        "Escape",
        "Tab",
        "Space",
        "Backspace",
        "Delete",
        "ArrowLeft",
        "ArrowRight",
        "ArrowUp",
        "ArrowDown",
        "Home",
        "End",
        "PageUp",
        "PageDown",
        "F1",
        "F2",
        "F3",
        "F4",
        "F5",
        "F6",
        "F7",
        "F8",
        "F9",
        "F10",
        "F11",
        "F12",
    ];
    ALL.iter().filter_map(|c| key_by_code(c)).find(|k| chord_name(*k) == Some(name))
}

fn key_from_json(event: &Value, platform: Platform) -> Result<KeyPress, String> {
    let chord = match event["key"].as_str() {
        Some(text) => Some(Chord::parse(text, platform).map_err(|why| Languages::english(&why))?),
        None => None,
    };
    let code = match event["code"].as_str() {
        Some(name) => key_by_code(name).ok_or_else(|| format!("no key with the code `{name}`"))?,
        None => match &chord {
            Some(c) => key_by_chord_name(&c.key).ok_or_else(|| format!("no key called `{}`", c.key))?,
            None => return Err("a key event needs `key` or `code`".into()),
        },
    };
    let mut held = keymap::Mods::default();
    if let Some(c) = &chord {
        held = keymap::Mods { ctrl: c.ctrl, shift: c.shift, alt: c.alt, logo: false };
        if c.cmd {
            match platform {
                Platform::Mac => held.logo = true,
                Platform::Other => {
                    held.ctrl = true;
                    held.shift = true;
                }
            }
        }
    }
    let right: Vec<&str> =
        event["right"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    for r in &right {
        if !["shift", "ctrl", "alt", "cmd", "super"].contains(r) {
            return Err(format!("no modifier called `{r}`"));
        }
    }
    let side = |held: bool, names: &[&str]| {
        held.then(|| if right.iter().any(|r| names.contains(r)) { Side::Right } else { Side::Left })
    };
    if event["super"].as_bool() == Some(true) {
        held.logo = true;
    }
    let locks: Vec<&str> =
        event["locks"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    if let Some(l) = locks.iter().find(|l| !["caps", "num"].contains(l)) {
        return Err(format!("no lock called `{l}`"));
    }
    let mods = Mods {
        shift: side(held.shift, &["shift"]),
        ctrl: side(held.ctrl, &["ctrl"]),
        alt: side(held.alt, &["alt"]),
        super_: side(held.logo, &["cmd", "super"]),
        caps_lock: locks.contains(&"caps"),
        num_lock: locks.contains(&"num"),
    };
    let dead = event["dead"].as_bool().unwrap_or(false);
    let unshifted = match event["unshifted"].as_str() {
        Some(u) => u.chars().next(),
        None => chord_name(code).filter(|n| n.chars().count() == 1).and_then(|n| n.chars().next()),
    };
    let text = match event["text"].as_str() {
        Some(t) => t.to_string(),
        None if dead => String::new(),
        None => default_text(code, held).unwrap_or_default(),
    };
    let action = match event["action"].as_str() {
        None | Some("press") => KeyAction::Press,
        Some("repeat") => KeyAction::Repeat,
        Some("release") => KeyAction::Release,
        Some(other) => return Err(format!("no key action `{other}`")),
    };
    Ok(KeyPress { code, text, unshifted, mods, action, dead })
}

/// What a key typed through `input` types when no `text` is given, on a
/// US layout: its character (Shift's for letters), unless Ctrl, ⌘ or
/// Super is held; Enter, Tab and Space their own; other keys nothing.
fn default_text(code: Key, held: keymap::Mods) -> Option<String> {
    if held.ctrl || held.logo {
        return None;
    }
    match chord_name(code)? {
        "enter" => Some("\r".into()),
        "tab" => Some("\t".into()),
        "space" => Some(" ".into()),
        k if k.chars().count() == 1 => Some(if held.shift { k.to_uppercase() } else { k.to_string() }),
        _ => None,
    }
}
