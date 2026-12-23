//! Tests of `settings.toml`: reading it, each setting's values, and editing it in place.

use super::edit::comment_of;
use super::*;

#[test]
fn an_empty_file_is_the_defaults() {
    assert_eq!(Settings::parse(""), (Settings::default(), vec![]));
}

#[test]
fn a_bad_value_is_reported_with_its_line_and_the_rest_applies() {
    let text = "terminal_font_size = 15\noption_as_alt = \"sideways\"\ntheme = \"solar\"\nwhat = 1\n";
    let (s, problems) = Settings::parse(text);
    assert_eq!(s.terminal_font_size, 15.0);
    assert_eq!(s.option_as_alt, OptionAsAlt::Off);
    assert_eq!(s.theme, ThemeChoice::Named("solar".into()));
    let lines: Vec<Option<usize>> = problems.iter().map(|p| p.line).collect();
    assert_eq!(lines, vec![Some(2), Some(4)], "{problems:?}");
    assert_eq!(problems[1].to_string(), "line 4: no setting called `what`");
}

#[test]
fn a_bad_value_keeps_what_applied_and_a_file_that_isnt_toml_changes_nothing() {
    let last = Settings { option_as_alt: OptionAsAlt::Left, ui_font_size: 15.0, ..Settings::default() };
    let (s, problems, toml) = Settings::parse_over("terminal_font_size = 16\noption_as_alt = 3\n", &last);
    assert!(toml);
    assert_eq!(s.option_as_alt, OptionAsAlt::Left, "kept");
    assert_eq!(s.ui_font_size, 13.0, "left out: the default");
    assert_eq!(s.terminal_font_size, 16.0);
    assert_eq!(problems[0].line, Some(2));
    let (s, problems, toml) = Settings::parse_over("terminal_font_size = 12\ncursor_style = \"ba", &last);
    assert!(!toml);
    assert_eq!(s, last.of_an_unread_file());
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].line, Some(2), "{problems:?}");
}

#[test]
fn a_theme_name_cant_reach_outside_the_themes_folder() {
    let (s, problems) = Settings::parse("theme = \"../x\"\n");
    assert_eq!(s.theme, ThemeChoice::Dark);
    assert_eq!(problems.len(), 1);
}

#[test]
fn an_edit_changes_only_its_line_and_keeps_everything_else() {
    let text = "# mine\nterminal_font_size = 14 # big\n\nsomething_newer = true\n";
    let v = |s: &str| toml::Value::String(s.into());
    let out = edit(text, "cursor_style", &v("bar")).unwrap();
    assert_eq!(out, "# mine\nterminal_font_size = 14 # big\n\nsomething_newer = true\ncursor_style = \"bar\"\n");
    let out = edit(&out, "cursor_style", &v("underline")).unwrap();
    assert!(out.ends_with("cursor_style = \"underline\"\n"), "{out}");
    // The default: the line goes.
    let out = edit(&out, "cursor_style", &v("block")).unwrap();
    assert_eq!(out, text);
    let out = edit(text, "terminal_font_size", &toml::Value::Integer(13)).unwrap();
    assert_eq!(out, "# mine\n\nsomething_newer = true\n");
    // Into an empty file, and above a table someone added.
    assert_eq!(edit("", "theme", &v("light")).unwrap(), "theme = \"light\"\n");
    assert_eq!(
        edit("theme = \"dark\"\n[later]\nx = 1\n", "cursor_blink", &toml::Value::Boolean(false)).unwrap(),
        "theme = \"dark\"\ncursor_blink = false\n[later]\nx = 1\n",
    );
}

#[test]
fn an_edit_keeps_the_files_line_endings_and_the_lines_own_comment() {
    let v = |s: &str| toml::Value::String(s.into());
    let crlf = "# mine\r\nterminal_font_size = 14\r\n";
    assert_eq!(edit(crlf, "theme", &v("light")).unwrap(), "# mine\r\nterminal_font_size = 14\r\ntheme = \"light\"\r\n");
    assert_eq!(edit(crlf, "terminal_font_size", &toml::Value::Integer(13)).unwrap(), "# mine\r\n");
    let commented = "  terminal_font_size = 14   # big, for the projector\nterminal_font = \"Mono # 2\" # mine\n";
    assert_eq!(
        edit(commented, "terminal_font_size", &toml::Value::Integer(16)).unwrap(),
        "  terminal_font_size = 16   # big, for the projector\nterminal_font = \"Mono # 2\" # mine\n"
    );
    assert_eq!(
        edit(commented, "terminal_font", &v("Iosevka")).unwrap(),
        "  terminal_font_size = 14   # big, for the projector\nterminal_font = \"Iosevka\" # mine\n"
    );
    assert_eq!(comment_of("x = 'a#b' # c"), Some(10));
    assert_eq!(comment_of("x = \"a\\\"#b\""), None);
}

#[test]
fn an_edit_never_writes_over_a_file_it_cant_read_nor_writes_a_bad_value() {
    let broken = "terminal_font_size = 12\ncursor_style = \"ba";
    let err = edit(broken, "cursor_style", &toml::Value::String("bar".into())).unwrap_err();
    assert_eq!(err.line, Some(2));
    assert!(edit("", "cursor_style", &toml::Value::String("square".into())).is_err());
    assert!(edit("", "nope", &toml::Value::Boolean(true)).is_err());
    // A value over several lines can't be replaced by a line.
    let multi = "terminal_font = \"\"\"\nMono\n\"\"\"\n";
    assert!(edit(multi, "terminal_font", &toml::Value::String("Other".into())).is_err());
}

#[test]
fn the_bell_sound_is_a_name_or_off() {
    // Glass on macOS, the sound theme's `complete` on Linux.
    assert_eq!(Settings::default().bell_sound.as_deref(), Some(BELL_SOUND));
    let (s, problems) = Settings::parse("bell_sound = \"Blow\"\n");
    assert!(problems.is_empty());
    assert_eq!(s.bell_sound.as_deref(), Some("Blow"));
    let (s, problems) = Settings::parse("bell_sound = \"off\"\n");
    assert!(problems.is_empty());
    assert_eq!(s.bell_sound, None);
    assert_eq!(s.value("bell_sound"), Some(toml::Value::String("off".into())));
    // Never a path, nor nothing: the default stays, and the line is reported.
    for bad in ["\"/tmp/x.aiff\"", "\"../Glass\"", "\"\"", "\".hidden\"", "true"] {
        let (s, problems) = Settings::parse(&format!("bell_sound = {bad}\n"));
        assert_eq!(s.bell_sound.as_deref(), Some(BELL_SOUND), "{bad}");
        assert_eq!(problems.len(), 1, "{bad}");
    }
    // Back to the default takes the line out of the file.
    let v = toml::Value::String(BELL_SOUND.into());
    assert_eq!(edit("bell_sound = \"Blow\"\n", "bell_sound", &v).unwrap(), "");
}

#[test]
fn notifications_are_for_your_agents_by_default_and_may_be_all_or_off() {
    // "mine" by default, which has no line in the file.
    assert_eq!(Settings::default().notify, Notify::Mine);
    for (text, want) in [("all", Notify::All), ("off", Notify::Off), ("mine", Notify::Mine)] {
        let (s, problems) = Settings::parse(&format!("notify = \"{text}\"\n"));
        assert_eq!((s.notify, problems.len()), (want, 0), "{text}");
        assert_eq!(s.value("notify"), Some(toml::Value::String(text.into())));
    }
    for bad in ["\"always\"", "true", "\"\""] {
        let (s, problems) = Settings::parse(&format!("notify = {bad}\n"));
        assert_eq!(s.notify, Notify::Mine, "{bad}");
        assert!(problems[0].message.contains("`notify` should be"), "{problems:?}");
    }
    let v = |s: &str| toml::Value::String(s.into());
    let out = edit("theme = \"light\"\n", "notify", &v("off")).unwrap();
    assert_eq!(out, "theme = \"light\"\nnotify = \"off\"\n");
    assert_eq!(edit(&out, "notify", &v("mine")).unwrap(), "theme = \"light\"\n");
}

#[test]
fn the_echo_voice_is_the_systems_or_a_voices_identifier() {
    assert_eq!(Settings::default().echo_voice, None);
    let (s, problems) = Settings::parse("echo_voice = \"com.apple.voice.compact.en-GB.Daniel\"\n");
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(s.echo_voice.as_deref(), Some("com.apple.voice.compact.en-GB.Daniel"));
    assert_eq!(s.value("echo_voice"), Some(toml::Value::String("com.apple.voice.compact.en-GB.Daniel".into())));
    let (s, problems) = Settings::parse("echo_voice = \"system\"\n");
    assert!(problems.is_empty() && s.echo_voice.is_none());
    assert_eq!(Settings::default().value("echo_voice"), Some(toml::Value::String("system".into())));
    for bad in ["\"/tmp/voice\"", "\"\"", "3"] {
        let (s, problems) = Settings::parse(&format!("echo_voice = {bad}\n"));
        assert_eq!(s, Settings::default(), "{bad}");
        assert_eq!(problems.len(), 1, "{bad}");
    }
}

#[test]
fn an_agents_sounds_are_names_or_off_and_repeat_until_seen_by_default() {
    // Blow and Glass on macOS; once until seen.
    let d = Settings::default();
    assert_eq!(d.needs_you_sound.as_deref(), Some(NEEDS_YOU_SOUND));
    assert_eq!(d.finished_sound.as_deref(), Some(FINISHED_SOUND));
    assert_eq!(d.agent_sound_repeat, AgentRepeat::UntilSeen);
    if cfg!(target_os = "macos") {
        assert_eq!((NEEDS_YOU_SOUND, FINISHED_SOUND), ("Blow", "Glass"));
    }
    let text = "needs_you_sound = \"Ping\"\nfinished_sound = \"off\"\nagent_sound_repeat = \"every\"\n";
    let (s, problems) = Settings::parse(text);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!((s.needs_you_sound.as_deref(), s.finished_sound.as_deref()), (Some("Ping"), None));
    assert_eq!(s.agent_sound_repeat, AgentRepeat::Every);
    for (key, bad) in
        [("needs_you_sound", "\"/tmp/x.aiff\""), ("finished_sound", "1"), ("agent_sound_repeat", "\"always\"")]
    {
        let (s, problems) = Settings::parse(&format!("{key} = {bad}\n"));
        assert_eq!(s, Settings::default(), "{key}");
        assert_eq!(problems.len(), 1, "{key}");
    }
}

#[test]
fn every_setting_reads_back_from_its_value() {
    let s = Settings {
        theme: ThemeChoice::Named("mine".into()),
        terminal_font: "Iosevka".into(),
        terminal_font_size: 15.5,
        ui_font_size: 14.0,
        ui_font: UiFont::IbmPlexSans,
        sounds: false,
        option_as_alt: OptionAsAlt::Both,
        cursor_style: CursorStyle::Underline,
        cursor_blink: false,
        clipboard_writes: false,
        local_echo: LocalEcho::Always,
        keep_terminals: false,
        editor: Some("other-editor".into()),
        agent: Some("some-agent".into()),
        bell_sound: Some("Blow".into()),
        needs_you_sound: None,
        finished_sound: Some("Hero".into()),
        echo_voice: Some("com.apple.voice.compact.en-GB.Daniel".into()),
        agent_sound_repeat: AgentRepeat::Every,
        notify: Notify::Off,
        usage_reports: UsageReports::Off,
    };
    let mut back = Settings::default();
    for key in KEYS {
        back.set(key, &s.value(key).unwrap()).unwrap();
    }
    assert_eq!(back, s);
    assert_eq!(s.to_json()["terminal_font_size"], 15.5);
    assert_eq!(s.to_json()["ui_font_size"], 14.0);
}

#[test]
fn terminals_are_kept_unless_the_setting_says_not() {
    // On by default, a switch in the file.
    assert!(Settings::default().keep_terminals);
    let (s, problems) = Settings::parse("keep_terminals = false\n");
    assert_eq!((s.keep_terminals, problems.len()), (false, 0));
    let (s, problems) = Settings::parse("keep_terminals = \"no\"\n");
    assert!(s.keep_terminals, "a bad value keeps the default");
    assert!(problems[0].message.contains("true or false"), "{problems:?}");
}

#[test]
fn the_favourite_agent_is_a_catalog_id_and_the_most_used_has_no_line() {
    let (s, problems) = Settings::parse("agent = \"claude-code\"\n");
    assert_eq!((s.agent.as_deref(), problems.len()), (Some("claude-code"), 0));
    let (s, problems) = Settings::parse("agent = \"\"\n");
    assert_eq!((s.agent, problems.len()), (None, 0), "empty: the most used");
    let (s, problems) = Settings::parse("agent = \"Claude Code\"\n");
    assert_eq!(s.agent, None);
    assert!(problems[0].message.contains("agent catalog"), "{problems:?}");
    assert_eq!(Settings::default().value("agent"), None);
    assert_eq!(Settings::default().to_json()["agent"], serde_json::Value::Null);
    // Chosen in the form, then "Most used": the line comes and goes.
    let v = |s: &str| toml::Value::String(s.into());
    let text = "theme = \"light\"\n";
    let out = edit(text, "agent", &v("codex")).unwrap();
    assert_eq!(out, "theme = \"light\"\nagent = \"codex\"\n");
    assert_eq!(edit(&out, "agent", &v("")).unwrap(), text);
    assert!(edit(text, "agent", &v("../x")).is_err());
}

/// A TOML value as `settings.toml` would write it after `x = `.
fn toml_value(text: &str) -> toml::Value {
    let table: toml::Table = format!("x = {text}").parse().expect("a TOML value");
    table["x"].clone()
}

/// Every setting: a value it takes and how it is written back, a value it
/// refuses and the exact words why, and how the defaults write it.
#[test]
fn every_setting_takes_writes_keeps_and_refuses_in_its_own_words() {
    let quoted = |name: &str| Some(format!("\"{name}\""));
    // (key, a good value, as written back, a bad value, why it is refused, the default as written)
    type Case = (&'static str, &'static str, &'static str, &'static str, &'static str, Option<String>);
    let cases: Vec<Case> = vec![
        (
            "theme",
            "\"light\"",
            "\"light\"",
            "1",
            "`theme` should be \"dark\", \"light\", \"system\" or a theme's name",
            quoted("dark"),
        ),
        (
            "terminal_font",
            "\" Iosevka \"",
            "\"Iosevka\"",
            "\" \"",
            "`terminal_font` should be a font's name",
            quoted("JetBrains Mono"),
        ),
        (
            "terminal_font_size",
            "14.5",
            "14.5",
            "73",
            "`terminal_font_size` should be a size from 6 to 72",
            Some("13".into()),
        ),
        ("ui_font_size", "15", "15", "8.5", "`ui_font_size` should be a size from 9 to 24", Some("13".into())),
        (
            "ui_font",
            "\"ibm-plex-sans\"",
            "\"ibm-plex-sans\"",
            "\"comic\"",
            "`ui_font` should be \"manrope\" or \"ibm-plex-sans\"",
            quoted("manrope"),
        ),
        (
            "cursor_style",
            "\"bar\"",
            "\"bar\"",
            "\"beam\"",
            "`cursor_style` should be \"block\", \"bar\" or \"underline\"",
            quoted("block"),
        ),
        ("cursor_blink", "false", "false", "\"no\"", "`cursor_blink` should be true or false", Some("true".into())),
        (
            "option_as_alt",
            "\"left\"",
            "\"left\"",
            "\"on\"",
            "`option_as_alt` should be \"off\", \"left\", \"right\" or \"both\"",
            quoted("off"),
        ),
        ("clipboard_writes", "false", "false", "0", "`clipboard_writes` should be true or false", Some("true".into())),
        (
            "local_echo",
            "\"always\"",
            "\"always\"",
            "\"never\"",
            "`local_echo` should be \"remote\", \"always\" or \"off\"",
            quoted("remote"),
        ),
        (
            "keep_terminals",
            "false",
            "false",
            "\"yes\"",
            "`keep_terminals` should be true or false",
            Some("true".into()),
        ),
        (
            "editor",
            "\"vs-code\"",
            "\"vs-code\"",
            "\"VS Code\"",
            "`editor` should be the id of an editor in the agent catalog: lower-case letters, digits and dashes",
            None,
        ),
        (
            "agent",
            "\"claude\"",
            "\"claude\"",
            "\"Claude\"",
            "`agent` should be the id of an agent in the agent catalog: lower-case letters, digits and dashes",
            None,
        ),
        ("sounds", "false", "false", "\"off\"", "`sounds` should be true or false", Some("true".into())),
        (
            "bell_sound",
            "\"off\"",
            "\"off\"",
            "\"../x\"",
            "`bell_sound` should be a system sound's name (\"Glass\", \"Blow\") or \"off\"",
            quoted(BELL_SOUND),
        ),
        (
            "needs_you_sound",
            "\"Ping\"",
            "\"Ping\"",
            "\"/x\"",
            "`needs_you_sound` should be a system sound's name (\"Glass\", \"Blow\") or \"off\"",
            quoted(NEEDS_YOU_SOUND),
        ),
        (
            "finished_sound",
            "\"Hero\"",
            "\"Hero\"",
            "2",
            "`finished_sound` should be a system sound's name (\"Glass\", \"Blow\") or \"off\"",
            quoted(FINISHED_SOUND),
        ),
        (
            "echo_voice",
            "\"com.apple.voice.compact.en-GB.Daniel\"",
            "\"com.apple.voice.compact.en-GB.Daniel\"",
            "\"../v\"",
            "`echo_voice` should be a system voice's identifier (\"com.apple.voice.compact.en-GB.Daniel\") or \"system\"",
            quoted("system"),
        ),
        (
            "agent_sound_repeat",
            "\"every\"",
            "\"every\"",
            "\"always\"",
            "`agent_sound_repeat` should be \"until_seen\" or \"every\"",
            quoted("until_seen"),
        ),
        ("notify", "\"all\"", "\"all\"", "\"some\"", "`notify` should be \"mine\", \"all\" or \"off\"", quoted("mine")),
        ("usage_reports", "false", "false", "1", "`usage_reports` should be true or false", None),
    ];
    let keys: Vec<&str> = cases.iter().map(|case| case.0).collect();
    assert_eq!(keys, KEYS, "every setting, in the settings tab's order");
    for (key, good, written, bad, why, default) in cases {
        let defaults = Settings::default();
        assert_eq!(defaults.value(key).map(|v| v.to_string()), default, "{key}'s default");
        let mut set = Settings::default();
        assert_eq!(set.set(key, &toml_value(good)), Ok(()), "{key} = {good}");
        assert_eq!(set.value(key).map(|v| v.to_string()).as_deref(), Some(written), "{key} = {good}");
        let mut kept = Settings::default();
        kept.keep(key, &set);
        if key == "usage_reports" {
            // Never kept: what applied before isn't consent.
            set.usage_reports = UsageReports::Unknown;
        }
        assert_eq!(kept, set, "{key} is kept, and only it");
        let mut refused = Settings::default();
        assert_eq!(refused.set(key, &toml_value(bad)), Err(why.to_string()), "{key} = {bad}");
        assert_eq!(refused, defaults, "{key} = {bad} changes nothing");
    }
    let mut unknown = Settings::default();
    assert_eq!(unknown.set("what", &toml_value("1")), Err("no setting called `what`".to_string()));
    unknown.keep("what", &Settings { cursor_blink: false, ..Settings::default() });
    assert_eq!((unknown.value("what"), unknown), (None, Settings::default()));
}

/// Every word each setting of a few words takes, written back as it was given.
#[test]
fn every_word_of_each_setting_of_a_few_words_reads_back() {
    let words: [(&str, &[&str]); 5] = [
        ("option_as_alt", &["off", "left", "right", "both"]),
        ("cursor_style", &["block", "bar", "underline"]),
        ("local_echo", &["remote", "always", "off"]),
        ("agent_sound_repeat", &["until_seen", "every"]),
        ("notify", &["mine", "all", "off"]),
    ];
    for (key, words) in words {
        let mut seen = Vec::new();
        for word in words {
            let mut s = Settings::default();
            assert_eq!(s.set(key, &toml::Value::String(word.to_string())), Ok(()), "{key} = {word}");
            assert_eq!(s.value(key), Some(toml::Value::String(word.to_string())), "{key} = {word}");
            assert!(!seen.contains(&s), "{key} = {word} is a value of its own");
            seen.push(s);
        }
    }
}

/// Usage reports are on by default, and never guessed: unlike every other
/// setting, what applied before doesn't stand in for what can't be read.
#[test]
fn usage_reports_are_unknown_whenever_the_file_cant_say() {
    let of = |text: &str, last: UsageReports| {
        let last = Settings { usage_reports: last, ..Settings::default() };
        Settings::parse_over(text, &last).0.usage_reports
    };
    for last in [UsageReports::On, UsageReports::Off, UsageReports::Unknown] {
        assert_eq!(of("", last), UsageReports::LeftOut);
        assert_eq!(of("theme = \"dark\"\n", last), UsageReports::LeftOut, "cut short at a line's end");
        assert_eq!(of("usage_reports = true", last), UsageReports::On);
        assert_eq!(of("usage_reports = false", last), UsageReports::Off);
        for unreadable in ["usage_reports = \"false\"", "usage_reports = 0", "usage_reports = fal", "theme = \"da"] {
            assert_eq!(of(unreadable, last), UsageReports::Unknown, "{unreadable} after {last:?}");
        }
    }
    let unknown = Settings { usage_reports: UsageReports::Unknown, ..Settings::default() };
    assert_eq!(unknown.to_json()["usage_reports"], serde_json::Value::Null);
    // Turned on, the file says so: what it leaves out isn't on at once.
    let on = edit("usage_reports = false\n", "usage_reports", &toml::Value::Boolean(true)).unwrap();
    assert_eq!(on, "usage_reports = true\n");
    let shown =
        [UsageReports::On, UsageReports::LeftOut, UsageReports::Off, UsageReports::Unknown].map(|r| r.shown_on());
    assert_eq!(shown, [true, true, false, false]);
}
