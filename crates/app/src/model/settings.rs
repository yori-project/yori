//! `settings.toml`: only what differs from the defaults.
//! A bad value is reported with its line and the rest applies; the app
//! applies changes as the file changes (`config.rs` reads and watches
//! it), and the settings tab writes a change as an edit of the person's
//! own text ([`edit`](fn@edit)), keeping their other lines and comments.

use super::Problem;
use super::theme_choice::ThemeChoice;
use super::ui_font::UiFont;
use crate::language::Tag;

mod by_key;
mod choices;
mod edit;

pub(crate) use by_key::is_sound;
pub use choices::{AgentRepeat, CursorStyle, FolderMode, LinkBrowser, LocalEcho, Notify, OptionAsAlt, UsageReports};
pub use edit::edit;

pub(crate) const FONT_BASE: f32 = 13.;

/// The app's settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The language the app is in.
    pub language: Tag,
    /// The theme.
    pub theme: ThemeChoice,
    /// The terminal font's family.
    pub terminal_font: String,
    /// The terminal font's size, in points (logical pixels).
    pub terminal_font_size: f32,
    /// The UI's base font size.
    pub ui_font_size: f32,
    /// The UI's font.
    pub ui_font: UiFont,
    /// Option as Alt (macOS).
    pub option_as_alt: OptionAsAlt,
    /// The cursor's default shape.
    pub cursor_style: CursorStyle,
    /// Whether the cursor blinks by default.
    pub cursor_blink: bool,
    /// Whether programs may write the clipboard (OSC 52). Reads never.
    pub clipboard_writes: bool,
    /// Where typing is drawn before its echo.
    pub local_echo: LocalEcho,
    /// Whether every terminal the app starts is kept:
    /// it comes back as a shell after a reboot or a power cut.
    pub keep_terminals: bool,
    /// Where links clicked in terminals and chat open.
    pub open_links_in: LinkBrowser,
    /// How folders open in the sidebar (`tree` or `browse`).
    pub folder_mode: FolderMode,
    /// The editor a pin's quick action opens its folder in, by its agent
    /// catalog id: one the catalog lists as an editor;
    /// `None` (the default) for the catalog's first editor.
    pub editor: Option<String>,
    /// The favourite agent: the agent a pin's quick action
    /// starts, by its agent catalog id, where it's installed; `None` (the
    /// default, or `""`) for the most used there.
    pub agent: Option<String>,
    /// The bell's sound: a system sound's name (macOS)
    /// or a sound-theme event's (Linux), or `None` for off.
    pub bell_sound: Option<String>,
    /// Whether any sound plays: off silences the bell's and the agents'
    /// sounds, which keep what they are for when it's on again.
    pub sounds: bool,
    /// An agent's "needs you" sound: as `bell_sound`.
    pub needs_you_sound: Option<String>,
    /// An agent's "finished" sound: as `bell_sound`.
    pub finished_sound: Option<String>,
    /// The voice Echo reads in: a system
    /// voice's identifier, or `None` for the system's own voice.
    pub echo_voice: Option<String>,
    /// The input device for microphone pass-through: a device identifier, or
    /// `None` for the system's default microphone.
    pub mic_device: Option<String>,
    /// Whether an agent's sounds repeat before it has been seen.
    pub agent_sound_repeat: AgentRepeat,
    /// Which agents' notifications this app shows.
    pub notify: Notify,
    /// Whether the app sends its anonymous usage reports.
    pub usage_reports: UsageReports,
}

/// The bell's sound by default.
pub const BELL_SOUND: &str = if cfg!(target_os = "macos") { "Glass" } else { "complete" };
/// An agent's "needs you" sound by default.
pub const NEEDS_YOU_SOUND: &str = if cfg!(target_os = "macos") { "Blow" } else { "dialog-warning" };
/// An agent's "finished" sound by default.
pub const FINISHED_SOUND: &str = if cfg!(target_os = "macos") { "Glass" } else { "complete" };

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: Tag::english(),
            theme: ThemeChoice::Dark,
            terminal_font: "JetBrains Mono".into(),
            terminal_font_size: FONT_BASE,
            ui_font_size: FONT_BASE,
            ui_font: UiFont::default(),
            option_as_alt: OptionAsAlt::Off,
            cursor_style: CursorStyle::Block,
            cursor_blink: true,
            clipboard_writes: true,
            local_echo: LocalEcho::Remote,
            keep_terminals: true,
            open_links_in: LinkBrowser::Yori,
            folder_mode: FolderMode::Tree,
            editor: None,
            agent: None,
            bell_sound: Some(BELL_SOUND.into()),
            sounds: true,
            needs_you_sound: Some(NEEDS_YOU_SOUND.into()),
            finished_sound: Some(FINISHED_SOUND.into()),
            echo_voice: None,
            mic_device: None,
            agent_sound_repeat: AgentRepeat::UntilSeen,
            notify: Notify::Mine,
            usage_reports: UsageReports::LeftOut,
        }
    }
}

/// Every setting part 1 has, in the settings tab's order.
pub const KEYS: &[&str] = &[
    "language",
    "theme",
    "terminal_font",
    "terminal_font_size",
    "ui_font_size",
    "ui_font",
    "folder_mode",
    "cursor_style",
    "cursor_blink",
    "option_as_alt",
    "clipboard_writes",
    "local_echo",
    "keep_terminals",
    "open_links_in",
    "editor",
    "agent",
    "sounds",
    "bell_sound",
    "needs_you_sound",
    "finished_sound",
    "echo_voice",
    "mic_device",
    "agent_sound_repeat",
    "notify",
    "usage_reports",
];

/// The terminal font size's range.
pub const TERMINAL_FONT_SIZES: (f32, f32) = (6.0, 72.0);
/// The UI font size's range.
pub const UI_FONT_SIZES: (f32, f32) = (9.0, 24.0);

impl Settings {
    /// The defaults with what `text` sets, and what couldn't apply.
    pub fn parse(text: &str) -> (Settings, Vec<Problem>) {
        let (settings, problems, _) = Settings::parse_over(text, &Settings::default());
        (settings, problems)
    }

    /// What `text` sets, over the defaults, as a change to the settings
    /// that apply now (`last`): a setting the file leaves out is the
    /// default; one whose value is bad keeps `last`'s and is reported with
    /// its line; and a file that isn't TOML at all (half written, say)
    /// changes nothing. Usage reports alone are then unknown, never what
    /// they were. Whether the file was TOML.
    pub fn parse_over(text: &str, last: &Settings) -> (Settings, Vec<Problem>, bool) {
        let table: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => return (last.of_an_unread_file(), vec![Problem::from_toml(text, &e)], false),
        };
        let mut settings = Settings::default();
        let mut problems = Vec::new();
        for (key, value) in &table {
            if let Err(why) = settings.set(key, value) {
                settings.keep(key, last);
                problems.push(Problem::at(text, key, why));
            }
        }
        problems.sort_by_key(|p| p.line);
        (settings, problems, true)
    }

    /// What applies while the file can't be read: these, as they applied
    /// before, but for usage reports, which can't be known.
    pub fn of_an_unread_file(&self) -> Settings {
        Settings { usage_reports: UsageReports::Unknown, ..self.clone() }
    }

    /// Every setting, for `state`.
    pub fn to_json(&self) -> serde_json::Value {
        let mut out = serde_json::Map::new();
        for key in KEYS {
            let value = match self.value(key) {
                Some(toml::Value::String(s)) => serde_json::Value::String(s),
                Some(toml::Value::Boolean(b)) => serde_json::Value::Bool(b),
                Some(toml::Value::Integer(n)) => serde_json::json!(n as f64),
                Some(toml::Value::Float(n)) => serde_json::json!(n),
                _ => serde_json::Value::Null,
            };
            out.insert((*key).to_string(), value);
        }
        serde_json::Value::Object(out)
    }
}

impl Settings {
    /// The bell's sound, unless sounds are off.
    pub fn bell(&self) -> Option<String> {
        self.bell_sound.clone().filter(|_| self.sounds)
    }
}

#[cfg(test)]
mod tests;
