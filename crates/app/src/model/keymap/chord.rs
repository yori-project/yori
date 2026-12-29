//! One app key, a chord: read from `keys.toml`, made from a key press, and
//! labelled for the UI.

use super::{Mods, Platform};
use crate::language::{Said, Theirs, messages};

/// One app key: `cmd` (⌘, or Ctrl+Shift), other modifiers, and a key named
/// by its place on a US keyboard (`d`, `[`, `1`, `enter`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Chord {
    /// ⌘ on macOS; Ctrl+Shift elsewhere.
    pub cmd: bool,
    /// Ctrl, apart from `cmd`'s.
    pub ctrl: bool,
    /// Alt (Option).
    pub alt: bool,
    /// Shift, apart from `cmd`'s.
    pub shift: bool,
    /// The key.
    pub key: String,
}

impl Chord {
    /// The key that shows Yori's own layout, as `keys.toml` could write it:
    /// Ctrl+Alt+Shift+Escape, where `cmd` is Ctrl+Shift. No command has it.
    pub(super) fn layout_reset() -> Chord {
        Chord { cmd: true, ctrl: false, alt: true, shift: false, key: "escape".into() }
    }
}

const NAMED: &[&str] = &[
    "enter",
    "escape",
    "tab",
    "space",
    "backspace",
    "delete",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
];

/// A chord as `keys.toml` writes it, split into its modifiers and its key:
/// `cmd--` is `cmd` and `-`.
fn split_key(lower: &str) -> (&str, String) {
    if let Some(rest) = lower.strip_suffix("--") {
        return (rest, "-".to_string());
    }
    match lower.rsplit_once('-') {
        Some((mods, key)) => (mods, key.to_string()),
        None => ("", lower.to_string()),
    }
}

/// The glyph macOS draws for `key`, if it has one.
fn mac_glyph(key: &str) -> Option<&'static str> {
    match key {
        "left" => Some("←"),
        "right" => Some("→"),
        "up" => Some("↑"),
        "down" => Some("↓"),
        "backspace" => Some("⌫"),
        _ => None,
    }
}

/// Whether `key` names a key a chord can use.
fn is_key(key: &str) -> bool {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => c.is_ascii_lowercase() || c.is_ascii_digit() || "[],./;'-=`\\".contains(c),
        _ => NAMED.contains(&key),
    }
}

impl Chord {
    /// A chord from `cmd-shift-d`, `cmd-[` or `cmd--`, as `keys.toml`
    /// writes them, for `platform` (where ⌘ is Ctrl+Shift, `cmd-shift-…`
    /// is `cmd-…`).
    pub fn parse(text: &str, platform: Platform) -> Result<Chord, Said> {
        let lower = text.trim().to_ascii_lowercase();
        let (mods, key) = split_key(&lower);
        if !is_key(&key) {
            return Err(messages::config::no_key(Theirs::code(text)).into());
        }
        let mut chord = Chord { cmd: false, ctrl: false, alt: false, shift: false, key };
        for m in mods.split('-').filter(|m| !m.is_empty()) {
            if !chord.hold(m) {
                return Err(messages::config::no_key(Theirs::code(text)).into());
            }
        }
        if platform == Platform::Other && chord.cmd {
            chord.shift = false;
        }
        Ok(chord)
    }

    /// Hold modifier `m` too: whether it names one.
    fn hold(&mut self, m: &str) -> bool {
        match m {
            "cmd" => self.cmd = true,
            "ctrl" => self.ctrl = true,
            "alt" | "option" => self.alt = true,
            "shift" => self.shift = true,
            _ => return false,
        }
        true
    }

    /// The chord a key press makes, with `mods` held, on `platform`. On
    /// Linux and Windows, Ctrl and Shift together are `cmd`.
    pub fn from_press(mods: Mods, key: &str, platform: Platform) -> Chord {
        let mut chord =
            Chord { cmd: false, ctrl: mods.ctrl, alt: mods.alt, shift: mods.shift, key: key.to_ascii_lowercase() };
        match platform {
            Platform::Mac => chord.cmd = mods.logo,
            Platform::Other => {
                if mods.ctrl && mods.shift {
                    chord.cmd = true;
                    chord.ctrl = false;
                    chord.shift = false;
                }
            }
        }
        chord
    }

    /// How the key reads in the UI: `⇧⌘D` on macOS, `Ctrl+Shift+Alt+D` elsewhere.
    pub fn label(&self, platform: Platform) -> String {
        let key = self.key_label(platform);
        match platform {
            Platform::Mac => self.mac_mods() + &key,
            Platform::Other => self.other_label(&key),
        }
    }

    /// How the key itself reads: a glyph for an arrow or Backspace on
    /// macOS, else its name with a capital.
    fn key_label(&self, platform: Platform) -> String {
        let glyph = mac_glyph(&self.key);
        match self.key.as_str() {
            _ if platform == Platform::Mac && glyph.is_some() => glyph.unwrap_or_default().to_string(),
            k if k.chars().count() == 1 => k.to_ascii_uppercase(),
            "pageup" => "PageUp".into(),
            "pagedown" => "PageDown".into(),
            k => {
                let mut c = k.chars();
                c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
            }
        }
    }

    /// The modifiers as macOS draws them, before the key: `⌃⌥⇧⌘`.
    fn mac_mods(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push('⌃');
        }
        if self.alt {
            s.push('⌥');
        }
        if self.shift {
            s.push('⇧');
        }
        if self.cmd {
            s.push('⌘');
        }
        s
    }

    /// The whole label elsewhere: `Ctrl+Shift+Alt+` and the key.
    fn other_label(&self, key: &str) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.ctrl || self.cmd {
            parts.push("Ctrl");
        }
        if self.shift || self.cmd {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        parts.push(key);
        parts.join("+")
    }
}
