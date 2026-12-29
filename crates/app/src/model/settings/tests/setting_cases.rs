//! Every setting with a value it takes and one it refuses.

use super::super::{BELL_SOUND, FINISHED_SOUND, NEEDS_YOU_SOUND};
use DefaultValue::{Bare, Text, Unwritten};

/// How the defaults write a setting.
pub(super) enum DefaultValue {
    /// A string, in quotes.
    Text(&'static str),
    /// A number or a boolean.
    Bare(&'static str),
    /// Not at all.
    Unwritten,
}

impl DefaultValue {
    pub(super) fn written(&self) -> Option<String> {
        match self {
            Text(text) => Some(format!("\"{text}\"")),
            Bare(value) => Some(value.to_string()),
            Unwritten => None,
        }
    }
}

/// A setting's key, a good value, that value as written back, a bad value,
/// why it is refused, and its default.
type Case = (&'static str, &'static str, &'static str, &'static str, &'static str, DefaultValue);

/// In the settings tab's order.
pub(super) const CASES: &[Case] = &[
    (
        "language",
        "\"ja\"",
        "\"ja\"",
        "\"x\"",
        "`language` should be a language's tag, such as \"en\" or \"ja\"",
        Text("en"),
    ),
    (
        "theme",
        "\"light\"",
        "\"light\"",
        "1",
        "`theme` should be \"dark\", \"light\", \"system\" or a theme's name",
        Text("dark"),
    ),
    (
        "terminal_font",
        "\" Iosevka \"",
        "\"Iosevka\"",
        "\" \"",
        "`terminal_font` should be a font's name",
        Text("JetBrains Mono"),
    ),
    ("terminal_font_size", "14.5", "14.5", "73", "`terminal_font_size` should be a number from 6 to 72", Bare("13")),
    ("ui_font_size", "15", "15", "8.5", "`ui_font_size` should be a number from 9 to 24", Bare("13")),
    (
        "ui_font",
        "\"ibm-plex-sans\"",
        "\"ibm-plex-sans\"",
        "\"comic\"",
        "`ui_font` should be \"manrope\" or \"ibm-plex-sans\"",
        Text("manrope"),
    ),
    (
        "cursor_style",
        "\"bar\"",
        "\"bar\"",
        "\"beam\"",
        "`cursor_style` should be \"block\", \"bar\" or \"underline\"",
        Text("block"),
    ),
    ("cursor_blink", "false", "false", "\"no\"", "`cursor_blink` should be true or false", Bare("true")),
    (
        "option_as_alt",
        "\"left\"",
        "\"left\"",
        "\"on\"",
        "`option_as_alt` should be \"off\", \"left\", \"right\" or \"both\"",
        Text("off"),
    ),
    ("clipboard_writes", "false", "false", "0", "`clipboard_writes` should be true or false", Bare("true")),
    (
        "local_echo",
        "\"always\"",
        "\"always\"",
        "\"never\"",
        "`local_echo` should be \"remote\", \"always\" or \"off\"",
        Text("remote"),
    ),
    ("keep_terminals", "false", "false", "\"yes\"", "`keep_terminals` should be true or false", Bare("true")),
    (
        "open_links_in",
        "\"system\"",
        "\"system\"",
        "\"chrome\"",
        "`open_links_in` should be \"yori\" or \"system\"",
        Text("yori"),
    ),
    (
        "folder_mode",
        "\"browse\"",
        "\"browse\"",
        "\"flat\"",
        "`folder_mode` should be \"tree\" or \"browse\"",
        Text("tree"),
    ),
    (
        "editor",
        "\"vs-code\"",
        "\"vs-code\"",
        "\"VS Code\"",
        "`editor` should be an id from the agent catalog: lower-case letters, digits and dashes",
        Unwritten,
    ),
    (
        "agent",
        "\"claude\"",
        "\"claude\"",
        "\"Claude\"",
        "`agent` should be an id from the agent catalog: lower-case letters, digits and dashes",
        Unwritten,
    ),
    ("sounds", "false", "false", "\"off\"", "`sounds` should be true or false", Bare("true")),
    (
        "bell_sound",
        "\"off\"",
        "\"off\"",
        "\"../x\"",
        "`bell_sound` should be a system sound's name (\"Glass\", \"Blow\") or \"off\"",
        Text(BELL_SOUND),
    ),
    (
        "needs_you_sound",
        "\"Ping\"",
        "\"Ping\"",
        "\"/x\"",
        "`needs_you_sound` should be a system sound's name (\"Glass\", \"Blow\") or \"off\"",
        Text(NEEDS_YOU_SOUND),
    ),
    (
        "finished_sound",
        "\"Hero\"",
        "\"Hero\"",
        "2",
        "`finished_sound` should be a system sound's name (\"Glass\", \"Blow\") or \"off\"",
        Text(FINISHED_SOUND),
    ),
    (
        "echo_voice",
        "\"com.apple.voice.compact.en-GB.Daniel\"",
        "\"com.apple.voice.compact.en-GB.Daniel\"",
        "\"../v\"",
        "`echo_voice` should be a system voice's identifier (\"com.apple.voice.compact.en-GB.Daniel\") or \"system\"",
        Text("system"),
    ),
    (
        "mic_device",
        "\"USB Headset\"",
        "\"USB Headset\"",
        "\" \"",
        "`mic_device` should be a microphone's name or \"system\"",
        Text("system"),
    ),
    (
        "agent_sound_repeat",
        "\"every\"",
        "\"every\"",
        "\"always\"",
        "`agent_sound_repeat` should be \"until_seen\" or \"every\"",
        Text("until_seen"),
    ),
    ("notify", "\"all\"", "\"all\"", "\"some\"", "`notify` should be \"mine\", \"all\" or \"off\"", Text("mine")),
    ("usage_reports", "false", "false", "1", "`usage_reports` should be true or false", Unwritten),
];
