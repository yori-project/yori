//! App keys: chords, the default map per platform, and `keys.toml`'s
//! overrides.
//!
//! The defaults are data files (`keymaps/*.toml`), read with the same
//! parser as a user's `keys.toml`, which holds only their overrides. `cmd`
//! means ⌘ on macOS and Ctrl+Shift elsewhere, so one file works on every
//! platform. A binding without `cmd` is refused: plain Ctrl, Alt and
//! Ctrl+number always reach the program. A key may also send text of the
//! user's own (`"cmd-shift-g" = { send = "git status\r" }`).

use super::Problem;
use super::commands::Command;
use std::collections::HashMap;

mod chord;

pub use chord::Chord;

/// Which keyboard conventions apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// ⌘ is its own key.
    Mac,
    /// Linux and Windows: ⌘ is Ctrl+Shift.
    Other,
}

impl Platform {
    /// The platform this app was built for.
    pub fn current() -> Platform {
        if cfg!(target_os = "macos") { Platform::Mac } else { Platform::Other }
    }
}

/// The modifier keys held, as the keyboard reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    /// Control.
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt (Option on macOS).
    pub alt: bool,
    /// The logo key (⌘ on macOS).
    pub logo: bool,
}

/// The most a text key sends: one input, as a paste's piece is.
pub const MAX_SEND: usize = 64 << 10;

/// Which chord runs which command.
#[derive(Debug, Clone)]
pub struct Keymap {
    platform: Platform,
    bindings: HashMap<Chord, Command>,
    /// The text each [`Command::SendText`] key sends.
    texts: HashMap<Chord, String>,
    /// `yori attach`'s prefix key from `keys.toml`'s `[attach]`, if set.
    pub attach_prefix: Option<String>,
}

impl Keymap {
    /// The default keys of `platform`.
    pub fn defaults(platform: Platform) -> Keymap {
        let text = match platform {
            Platform::Mac => include_str!("../../keymaps/macos.toml"),
            Platform::Other => include_str!("../../keymaps/linux.toml"),
        };
        let mut map = Keymap { platform, bindings: HashMap::new(), texts: HashMap::new(), attach_prefix: None };
        // The shipped files are checked by a test; nothing here can fail.
        let _ = map.apply(text);
        map
    }

    /// Apply a `keys.toml` over this map: each line that binds a key
    /// replaces its binding (`""` unbinds it). A line that can't apply is
    /// refused with why, and the rest of the file still applies.
    pub fn apply(&mut self, text: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        let table: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => return vec![Problem::from_toml(text, &e)],
        };
        for (section, value) in &table {
            problems.extend(self.apply_section(text, section, value));
        }
        problems.sort_by_key(|p| p.line);
        problems
    }

    /// Apply one section of `text`, `[app]` or `[attach]`: what it couldn't.
    fn apply_section(&mut self, text: &str, section: &str, value: &toml::Value) -> Vec<Problem> {
        let Some(entries) = value.as_table() else {
            return vec![Problem::at(text, section, format!("`{section}` should be a table of keys"))];
        };
        match section {
            "app" => self.bind_all(text, entries),
            "attach" => self.apply_attach(text, entries),
            _ => vec![Problem::at(text, section, format!("no section called `[{section}]`"))],
        }
    }

    /// Bind each of `[app]`'s keys: the ones that couldn't be, and why.
    fn bind_all(&mut self, text: &str, entries: &toml::Table) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (key, value) in entries {
            if let Err(why) = self.bind(key, value) {
                problems.push(Problem::at(text, key, why));
            }
        }
        problems
    }

    /// Take `[attach]`'s settings: the ones that couldn't be, and why.
    fn apply_attach(&mut self, text: &str, entries: &toml::Table) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (key, value) in entries {
            match (key.as_str(), value.as_str()) {
                ("prefix", Some(v)) if is_attach_prefix(v) => self.attach_prefix = Some(v.to_string()),
                ("prefix", _) => problems.push(Problem::at(
                    text,
                    key,
                    "the attach prefix must be a Ctrl key, such as \"ctrl-a\"".to_string(),
                )),
                _ => problems.push(Problem::at(text, key, format!("no attach setting called `{key}`"))),
            }
        }
        problems
    }

    fn bind(&mut self, key: &str, value: &toml::Value) -> Result<(), String> {
        let chord = Chord::parse(key, self.platform)?;
        if !chord.cmd {
            return Err(format!("`{key}` doesn't use cmd: app keys never take plain Ctrl or Alt from programs"));
        }
        if let Some(table) = value.as_table() {
            let text = sent_text(key, table)?;
            self.bindings.insert(chord.clone(), Command::SendText);
            self.texts.insert(chord, text.to_string());
            return Ok(());
        }
        let Some(id) = value.as_str() else {
            return Err(format!("`{key}` should name a command, as text, or be {{ send = \"text\" }}"));
        };
        if id.is_empty() {
            self.bindings.remove(&chord);
            self.texts.remove(&chord);
            return Ok(());
        }
        let command = key_command(id)?;
        self.texts.remove(&chord);
        self.bindings.insert(chord, command);
        Ok(())
    }

    /// The command `chord` runs, if any.
    pub fn command(&self, chord: &Chord) -> Option<Command> {
        self.bindings.get(chord).copied()
    }

    /// The command `chord` runs where nothing typed is a program's (a
    /// field, a card, a menu): none for keys for the program
    /// ([`Command::for_program`]), which are then the field's.
    pub fn app_command(&self, chord: &Chord) -> Option<Command> {
        self.command(chord).filter(|c| !c.for_program())
    }

    /// What `chord`'s command is run with: the text a
    /// [`Command::SendText`] key sends; nothing for any other.
    pub fn args(&self, chord: &Chord) -> Vec<String> {
        self.texts.get(chord).cloned().into_iter().collect()
    }

    /// The key that runs `command`, if one does (the shortest to read, if several).
    pub fn chord(&self, command: Command) -> Option<Chord> {
        // Find's commands share their keys.
        let runs = |c: Command| c == command || super::find_keys::same_key(c) == Some(command);
        let mut chords: Vec<&Chord> = self.bindings.iter().filter(|(_, c)| runs(**c)).map(|(k, _)| k).collect();
        chords.sort_by_key(|c| (c.alt as u8 + c.shift as u8 + c.ctrl as u8, c.key.clone()));
        chords.first().map(|c| (*c).clone())
    }

    /// The label of the key that runs `command`, if one does.
    pub fn label(&self, command: Command) -> Option<String> {
        self.chord(command).map(|c| c.label(self.platform))
    }

    /// The platform the map is for.
    pub fn platform(&self) -> Platform {
        self.platform
    }
}

/// The text key `key`'s `{ send = "text" }` sends.
fn sent_text<'a>(key: &str, table: &'a toml::Table) -> Result<&'a str, String> {
    match (table.get("send").and_then(|v| v.as_str()), table.len()) {
        (Some(text), 1) if text.len() > MAX_SEND => Err(format!("`{key}` sends more than 64 KiB: paste it instead")),
        (Some(text), 1) if !text.is_empty() => Ok(text),
        (Some(_), 1) => Err(format!("`{key}` sends nothing: give it the text to send")),
        _ => Err(format!("`{key}` should be {{ send = \"text\" }}, or name a command")),
    }
}

/// The command `id` names, if a key can run it alone.
fn key_command(id: &str) -> Result<Command, String> {
    let Some(command) = Command::from_id(id) else { return Err(format!("no command called `{id}`")) };
    if command.needs_argument() {
        return Err(format!("`{id}` needs a target, so a key can't run it alone"));
    }
    Ok(command)
}

/// `ctrl-` and one letter or `]`, `\`, `^`, `_`, `@`: a key that is one byte.
fn is_attach_prefix(v: &str) -> bool {
    let Some(rest) = v.strip_prefix("ctrl-") else { return false };
    let mut c = rest.chars();
    matches!((c.next(), c.next()), (Some(ch), None) if ch.is_ascii_lowercase() || "]\\^_@[".contains(ch))
}

#[cfg(test)]
mod tests;
