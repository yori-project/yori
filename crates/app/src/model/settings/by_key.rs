//! Each setting by its key: a row per setting saying how it is set from a
//! value, kept from other settings, and written as `settings.toml` writes it.

use super::{
    AgentRepeat, CursorStyle, FolderMode, LinkBrowser, LocalEcho, Notify, OptionAsAlt, Settings, TERMINAL_FONT_SIZES,
    UI_FONT_SIZES, UsageReports,
};
use crate::language::messages::config;
use crate::language::{Said, Tag, Theirs};
use crate::model::theme_choice::ThemeChoice;
use crate::model::ui_font::UiFont;
use toml::Value;

impl Settings {
    /// Take `key`'s value from `other`.
    pub(super) fn keep(&mut self, key: &str, other: &Settings) {
        if let Some(setting) = setting(key) {
            (setting.keep)(self, other);
        }
    }

    /// Set `key` to `value`, or say why it can't be.
    pub fn set(&mut self, key: &str, value: &toml::Value) -> Result<(), Said> {
        let setting = setting(key).ok_or_else(|| config::no_setting(Theirs::code(key)))?;
        (setting.set)(self, key, value)
    }

    /// `key`'s value, as `settings.toml` writes it.
    pub fn value(&self, key: &str) -> Option<toml::Value> {
        (setting(key)?.value)(self)
    }
}

/// One setting: its key, and how it is set, kept and written. Each is one
/// field's: what a value may be is said by the functions below.
struct Setting {
    key: &'static str,
    /// Set it from a value given for `key`, or say why it can't be.
    set: fn(&mut Settings, &str, &Value) -> Result<(), Said>,
    /// Take its value from other settings.
    keep: fn(&mut Settings, &Settings),
    /// As `settings.toml` writes it; `None` where its default has no value there.
    value: fn(&Settings) -> Option<Value>,
}

/// The setting called `key`.
fn setting(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|setting| setting.key == key)
}

/// Every setting.
const SETTINGS: &[Setting] = &[
    Setting {
        key: "language",
        set: |s, _, v| language(v).map(|tag| s.language = tag),
        keep: |s, o| s.language = o.language.clone(),
        value: |s| Some(Value::String(s.language.to_string())),
    },
    Setting {
        key: "theme",
        set: |s, _, v| theme_choice(v).map(|theme| s.theme = theme),
        keep: |s, o| s.theme = o.theme.clone(),
        value: |s| Some(Value::String(s.theme.id())),
    },
    Setting {
        key: "terminal_font",
        set: |s, _, v| font_name(v).map(|name| s.terminal_font = name),
        keep: |s, o| s.terminal_font = o.terminal_font.clone(),
        value: |s| Some(Value::String(s.terminal_font.clone())),
    },
    Setting {
        key: "terminal_font_size",
        set: |s, key, v| size(key, v, TERMINAL_FONT_SIZES).map(|n| s.terminal_font_size = n),
        keep: |s, o| s.terminal_font_size = o.terminal_font_size,
        value: |s| Some(size_value(s.terminal_font_size)),
    },
    Setting {
        key: "ui_font_size",
        set: |s, key, v| size(key, v, UI_FONT_SIZES).map(|n| s.ui_font_size = n),
        keep: |s, o| s.ui_font_size = o.ui_font_size,
        value: |s| Some(size_value(s.ui_font_size)),
    },
    Setting {
        key: "ui_font",
        set: |s, _, v| UiFont::from_setting(v.as_str()).map(|font| s.ui_font = font),
        keep: |s, o| s.ui_font = o.ui_font,
        value: |s| Some(Value::String(s.ui_font.id().into())),
    },
    Setting {
        key: "option_as_alt",
        set: |s, key, v| one_of(key, v, &OptionAsAlt::ALL, OptionAsAlt::as_str).map(|o| s.option_as_alt = o),
        keep: |s, o| s.option_as_alt = o.option_as_alt,
        value: |s| Some(Value::String(s.option_as_alt.as_str().into())),
    },
    Setting {
        key: "cursor_style",
        set: |s, key, v| one_of(key, v, &CursorStyle::ALL, CursorStyle::as_str).map(|c| s.cursor_style = c),
        keep: |s, o| s.cursor_style = o.cursor_style,
        value: |s| Some(Value::String(s.cursor_style.as_str().into())),
    },
    Setting {
        key: "cursor_blink",
        set: |s, key, v| on_or_off(key, v).map(|on| s.cursor_blink = on),
        keep: |s, o| s.cursor_blink = o.cursor_blink,
        value: |s| Some(Value::Boolean(s.cursor_blink)),
    },
    Setting {
        key: "clipboard_writes",
        set: |s, key, v| on_or_off(key, v).map(|on| s.clipboard_writes = on),
        keep: |s, o| s.clipboard_writes = o.clipboard_writes,
        value: |s| Some(Value::Boolean(s.clipboard_writes)),
    },
    Setting {
        key: "local_echo",
        set: |s, key, v| one_of(key, v, &LocalEcho::ALL, LocalEcho::as_str).map(|echo| s.local_echo = echo),
        keep: |s, o| s.local_echo = o.local_echo,
        value: |s| Some(Value::String(s.local_echo.as_str().into())),
    },
    Setting {
        key: "keep_terminals",
        set: |s, key, v| on_or_off(key, v).map(|on| s.keep_terminals = on),
        keep: |s, o| s.keep_terminals = o.keep_terminals,
        value: |s| Some(Value::Boolean(s.keep_terminals)),
    },
    Setting {
        key: "open_links_in",
        set: |s, key, v| one_of(key, v, &LinkBrowser::ALL, LinkBrowser::as_str).map(|b| s.open_links_in = b),
        keep: |s, o| s.open_links_in = o.open_links_in,
        value: |s| Some(Value::String(s.open_links_in.as_str().into())),
    },
    Setting {
        key: "folder_mode",
        set: |s, key, v| one_of(key, v, &FolderMode::ALL, FolderMode::as_str).map(|m| s.folder_mode = m),
        keep: |s, o| s.folder_mode = o.folder_mode,
        value: |s| Some(Value::String(s.folder_mode.as_str().into())),
    },
    Setting {
        key: "editor",
        set: |s, _, v| editor_id(v).map(|id| s.editor = Some(id)),
        keep: |s, o| s.editor = o.editor.clone(),
        // Unset: the catalog's first editor, which has no value here.
        value: |s| Some(Value::String(s.editor.clone()?)),
    },
    Setting {
        key: "agent",
        set: |s, _, v| agent_id(v).map(|id| s.agent = id),
        keep: |s, o| s.agent = o.agent.clone(),
        // Unset: the most used, which has no value here.
        value: |s| Some(Value::String(s.agent.clone()?)),
    },
    Setting {
        key: "sounds",
        set: |s, key, v| on_or_off(key, v).map(|on| s.sounds = on),
        keep: |s, o| s.sounds = o.sounds,
        value: |s| Some(Value::Boolean(s.sounds)),
    },
    Setting {
        key: "bell_sound",
        set: |s, key, v| sound(key, v).map(|sound| s.bell_sound = sound),
        keep: |s, o| s.bell_sound = o.bell_sound.clone(),
        value: |s| Some(sound_value(s.bell_sound.as_deref())),
    },
    Setting {
        key: "needs_you_sound",
        set: |s, key, v| sound(key, v).map(|sound| s.needs_you_sound = sound),
        keep: |s, o| s.needs_you_sound = o.needs_you_sound.clone(),
        value: |s| Some(sound_value(s.needs_you_sound.as_deref())),
    },
    Setting {
        key: "finished_sound",
        set: |s, key, v| sound(key, v).map(|sound| s.finished_sound = sound),
        keep: |s, o| s.finished_sound = o.finished_sound.clone(),
        value: |s| Some(sound_value(s.finished_sound.as_deref())),
    },
    Setting {
        key: "echo_voice",
        set: |s, _, v| voice(v).map(|voice| s.echo_voice = voice),
        keep: |s, o| s.echo_voice = o.echo_voice.clone(),
        value: |s| Some(Value::String(s.echo_voice.clone().unwrap_or_else(|| "system".into()))),
    },
    Setting {
        key: "mic_device",
        set: |s, _, v| mic_device(v).map(|device| s.mic_device = device),
        keep: |s, o| s.mic_device = o.mic_device.clone(),
        value: |s| Some(Value::String(s.mic_device.clone().unwrap_or_else(|| "system".into()))),
    },
    Setting {
        key: "agent_sound_repeat",
        set: |s, key, v| one_of(key, v, &AgentRepeat::ALL, AgentRepeat::as_str).map(|r| s.agent_sound_repeat = r),
        keep: |s, o| s.agent_sound_repeat = o.agent_sound_repeat,
        value: |s| Some(Value::String(s.agent_sound_repeat.as_str().into())),
    },
    Setting {
        key: "notify",
        set: |s, key, v| one_of(key, v, &Notify::ALL, Notify::as_str).map(|notify| s.notify = notify),
        keep: |s, o| s.notify = o.notify,
        value: |s| Some(Value::String(s.notify.as_str().into())),
    },
    Setting {
        key: "usage_reports",
        set: |s, key, v| on_or_off(key, v).map(|on| s.usage_reports = UsageReports::switched(on)),
        // What applied before isn't consent to a value that can't be read.
        keep: |s, _| s.usage_reports = UsageReports::Unknown,
        value: |s| s.usage_reports.as_bool().map(Value::Boolean),
    },
];

/// A language's tag. Which languages there are is the packs' to say.
fn language(value: &Value) -> Result<Tag, Said> {
    value.as_str().and_then(Tag::parse).ok_or_else(|| config::language_is().into())
}

/// A theme: `dark`, `light`, `system` or a theme's name.
fn theme_choice(value: &Value) -> Result<ThemeChoice, Said> {
    value.as_str().and_then(ThemeChoice::parse).ok_or_else(|| config::theme_is().into())
}

/// A font's name, its spaces around it dropped.
fn font_name(value: &Value) -> Result<String, Said> {
    match value.as_str() {
        Some(name) if !name.trim().is_empty() && name.len() <= 128 => Ok(name.trim().to_string()),
        _ => Err(config::terminal_font_is().into()),
    }
}

/// A size within `(lo, hi)`, a whole number or not.
fn size(key: &str, value: &Value, (lo, hi): (f32, f32)) -> Result<f32, Said> {
    let number = value.as_integer().map(|n| n as f64).or_else(|| value.as_float());
    match number.filter(|n| (f64::from(lo)..=f64::from(hi)).contains(n)) {
        Some(n) => Ok(n as f32),
        None => Err(config::number_is(Theirs::code(key), Theirs::number(lo), Theirs::number(hi)).into()),
    }
}

/// A size as `settings.toml` writes it: whole, or not.
fn size_value(n: f32) -> Value {
    if n.fract() == 0.0 { Value::Integer(n as i64) } else { Value::Float(f64::from(n)) }
}

/// One of `choices`, by the word `settings.toml` says it with (`word`);
/// refused with every word, in order.
fn one_of<T: Copy>(key: &str, value: &Value, choices: &[T], word: fn(T) -> &'static str) -> Result<T, Said> {
    let text = value.as_str();
    choices.iter().copied().find(|choice| Some(word(*choice)) == text).ok_or_else(|| {
        let words: Vec<String> = choices.iter().map(|choice| format!("\"{}\"", word(*choice))).collect();
        let (last, rest) = words.split_last().expect("a setting of words has some");
        config::one_of(Theirs::code(key), Theirs::code(rest.join(", ")), Theirs::code(last)).into()
    })
}

/// A setting that is on or off, or what's wrong with it.
fn on_or_off(key: &str, value: &Value) -> Result<bool, Said> {
    value.as_bool().ok_or_else(|| config::true_or_false(Theirs::code(key)).into())
}

/// The editor's catalog id. Which ids are editors is the catalog's to say,
/// where it's used.
fn editor_id(value: &Value) -> Result<String, Said> {
    match value.as_str() {
        Some(id) if is_id(id) => Ok(id.to_string()),
        _ => Err(config::catalog_id_is(Theirs::code("editor")).into()),
    }
}

/// The favourite agent's catalog id; `""` is the most used, as leaving it
/// out is. Which ids are agents is the catalog's to say, where it's used.
fn agent_id(value: &Value) -> Result<Option<String>, Said> {
    match value.as_str() {
        Some("") => Ok(None),
        Some(id) if is_id(id) => Ok(Some(id.to_string())),
        _ => Err(config::catalog_id_is(Theirs::code("agent")).into()),
    }
}

/// A sound, or `None` for "off": a name, never a path, for the bell's and
/// the agent's sounds alike; the OS finds the sound.
fn sound(key: &str, value: &Value) -> Result<Option<String>, Said> {
    match value.as_str() {
        Some("off") => Ok(None),
        Some(name) if is_sound(name) => Ok(Some(name.to_string())),
        _ => Err(config::sound_is(Theirs::code(key)).into()),
    }
}

/// A sound as `settings.toml` writes it: its name, or "off".
fn sound_value(sound: Option<&str>) -> Value {
    Value::String(sound.unwrap_or("off").to_string())
}

/// The voice Echo reads in, or `None` for the system's: a voice's
/// identifier as the OS lists it, never a path; one the OS no longer has
/// reads in the system's voice.
fn voice(value: &Value) -> Result<Option<String>, Said> {
    match value.as_str() {
        Some("system") => Ok(None),
        Some(id) if is_voice(id) => Ok(Some(id.to_string())),
        _ => Err(config::voice_is().into()),
    }
}

/// The input microphone device name/id, or `None` for `"system"` default.
fn mic_device(value: &Value) -> Result<Option<String>, Said> {
    match value.as_str().map(str::trim) {
        Some("system") => Ok(None),
        Some(name) if !name.is_empty() && name.len() <= 256 && !name.chars().any(char::is_control) => {
            Ok(Some(name.to_string()))
        }
        _ => Err(config::mic_device_is().into()),
    }
}

/// A sound's name, as `bell_sound` names one: letters, digits, spaces,
/// `-`, `_` and `.`, never a path.
pub(crate) fn is_sound(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        && !name.starts_with('.')
}

/// A voice's identifier, as the OS lists its voices: dotted words, never
/// a path.
fn is_voice(id: &str) -> bool {
    !id.trim().is_empty()
        && id.len() <= 128
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !id.starts_with('.')
}

/// A catalog id, as the `editor` and `agent` settings name one.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
