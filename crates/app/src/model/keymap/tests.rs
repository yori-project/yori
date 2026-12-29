//! App keys' tests: chords, the default maps and `keys.toml`'s overrides.

use super::*;

#[test]
fn the_shipped_maps_parse_cleanly_and_bind_the_gates_keys() {
    for platform in [Platform::Mac, Platform::Other] {
        let text = match platform {
            Platform::Mac => include_str!("../../../keymaps/macos.toml"),
            Platform::Other => include_str!("../../../keymaps/linux.toml"),
        };
        let mut map = Keymap { platform, bindings: HashMap::new(), texts: HashMap::new(), attach_prefix: None };
        assert_eq!(map.apply(text), vec![], "{platform:?}");
        let d = Chord::parse("cmd-d", platform).unwrap();
        assert_eq!(map.command(&d), Some(Command::SplitRight));
        assert_eq!(map.command(&Chord::parse("cmd-]", platform).unwrap()), Some(Command::NextPane));
        assert_eq!(map.command(&Chord::parse("cmd-w", platform).unwrap()), Some(Command::ClosePane));
        assert!(map.chord(Command::SplitDown).is_some());
    }
    let mac = Keymap::defaults(Platform::Mac);
    assert_eq!(mac.label(Command::SplitDown).as_deref(), Some("⇧⌘D"));
    let linux = Keymap::defaults(Platform::Other);
    assert_eq!(linux.label(Command::SplitDown).as_deref(), Some("Ctrl+Shift+Alt+D"));
    assert_eq!(linux.label(Command::Jump).as_deref(), Some("Ctrl+Shift+K"));
}

#[test]
fn a_press_makes_the_chord_of_its_platform() {
    let mods = Mods { ctrl: true, shift: true, ..Mods::default() };
    assert_eq!(Chord::from_press(mods, "d", Platform::Other), Chord::parse("cmd-d", Platform::Other).unwrap());
    let mods = Mods { logo: true, shift: true, ..Mods::default() };
    assert_eq!(Chord::from_press(mods, "d", Platform::Mac), Chord::parse("cmd-shift-d", Platform::Mac).unwrap());
    // Plain Ctrl is never cmd.
    let mods = Mods { ctrl: true, ..Mods::default() };
    assert!(!Chord::from_press(mods, "d", Platform::Other).cmd);
}

#[test]
fn overrides_rebind_unbind_and_refuse_with_the_line() {
    let mut map = Keymap::defaults(Platform::Mac);
    let text = "[app]\n\"cmd-e\" = \"pane.split-down\"\n\"cmd-w\" = \"\"\n\"ctrl-a\" = \"pane.close\"\n\"cmd-q\" = \"no.such\"\n\"cmd-??\" = \"jump\"\n\"cmd-o\" = \"session.open\"\n[attach]\nprefix = \"ctrl-a\"\n";
    let problems = map.apply(text);
    assert_eq!(map.command(&Chord::parse("cmd-e", Platform::Mac).unwrap()), Some(Command::SplitDown));
    assert_eq!(map.command(&Chord::parse("cmd-w", Platform::Mac).unwrap()), None);
    assert_eq!(map.command(&Chord::parse("ctrl-a", Platform::Mac).unwrap()), None);
    let lines: Vec<Option<usize>> = problems.iter().map(|p| p.line).collect();
    assert_eq!(lines, vec![Some(4), Some(5), Some(6), Some(7)], "{problems:?}");
    assert!(problems[0].message.in_english().contains("doesn't use cmd"), "{problems:?}");
    assert!(problems[1].message.in_english().contains("no command called `no.such`"), "{problems:?}");
    assert!(problems[2].message.in_english().contains("can't read the key"), "{problems:?}");
    assert_eq!(map.attach_prefix.as_deref(), Some("ctrl-a"));
    // The rest still applies: cmd-d is untouched.
    assert_eq!(map.command(&Chord::parse("cmd-d", Platform::Mac).unwrap()), Some(Command::SplitRight));
}

#[test]
fn a_file_that_isnt_toml_is_one_problem_and_changes_nothing() {
    let mut map = Keymap::defaults(Platform::Mac);
    let problems = map.apply("[app]\n\"cmd-d\" = \n");
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].line, Some(2), "{problems:?}");
    assert_eq!(map.command(&Chord::parse("cmd-d", Platform::Mac).unwrap()), Some(Command::SplitRight));
}

#[test]
fn a_bad_attach_prefix_is_refused() {
    let mut map = Keymap::defaults(Platform::Mac);
    let problems = map.apply("[attach]\nprefix = \"alt-a\"\n");
    assert_eq!(problems.len(), 1);
    assert_eq!(map.attach_prefix, None);
}

#[test]
fn a_key_sends_text_of_your_own_and_a_bad_one_is_refused() {
    let mut map = Keymap::defaults(Platform::Mac);
    let text = "[app]\n\"cmd-shift-g\" = { send = \"git status\\r\" }\n\"cmd-e\" = { send = \"\" }\n\"cmd-y\" = { run = \"x\" }\n\"cmd-left\" = { send = \"\\u0001\" }\n";
    let problems = map.apply(text);
    let g = Chord::parse("cmd-shift-g", Platform::Mac).unwrap();
    assert_eq!(map.command(&g), Some(Command::SendText));
    assert_eq!(map.args(&g), vec!["git status\r".to_string()]);
    assert_eq!(map.args(&Chord::parse("cmd-left", Platform::Mac).unwrap()), vec!["\u{1}".to_string()]);
    let lines: Vec<Option<usize>> = problems.iter().map(|p| p.line).collect();
    assert_eq!(lines, vec![Some(3), Some(4)], "{problems:?}");
    assert!(problems[0].message.in_english().contains("sends nothing"), "{problems:?}");
    // A command over it again takes its text away; so does unbinding.
    map.apply("[app]\n\"cmd-shift-g\" = \"jump\"\n\"cmd-left\" = \"\"\n");
    assert_eq!(map.command(&g), Some(Command::Jump));
    assert!(map.args(&g).is_empty());
    assert_eq!(map.command(&Chord::parse("cmd-left", Platform::Mac).unwrap()), None);
    // Plain Ctrl still never binds, even to text.
    assert_eq!(map.apply("[app]\n\"ctrl-g\" = { send = \"x\" }\n").len(), 1);
    // Too much to send as typed is refused as the file is read.
    let big = format!("[app]\n\"cmd-shift-h\" = {{ send = \"{}\" }}\n", "x".repeat(MAX_SEND + 1));
    let problems = map.apply(&big);
    assert!(problems.len() == 1 && problems[0].message.in_english().contains("64 KiB"), "{problems:?}");
    assert_eq!(map.command(&Chord::parse("cmd-shift-h", Platform::Mac).unwrap()), None);
}

#[test]
fn keys_for_the_program_are_a_fields_own_where_a_field_has_the_keyboard() {
    let mut map = Keymap::defaults(Platform::Mac);
    map.apply("[app]\n\"cmd-shift-g\" = { send = \"ls\\r\" }\n");
    for key in ["cmd-left", "cmd-right", "cmd-backspace", "cmd-shift-g"] {
        let chord = Chord::parse(key, Platform::Mac).unwrap();
        assert!(map.command(&chord).is_some_and(Command::for_program), "{key}");
        assert_eq!(map.app_command(&chord), None, "{key}");
    }
    let up = Chord::parse("cmd-up", Platform::Mac).unwrap();
    assert_eq!(map.app_command(&up), Some(Command::PreviousPrompt));
}

#[test]
fn the_line_and_scroll_keys_of_each_platform() {
    let mac = Keymap::defaults(Platform::Mac);
    let on = |map: &Keymap, key: &str| map.command(&Chord::parse(key, map.platform()).unwrap());
    assert_eq!(on(&mac, "cmd-left"), Some(Command::LineStart));
    assert_eq!(on(&mac, "cmd-right"), Some(Command::LineEnd));
    assert_eq!(on(&mac, "cmd-backspace"), Some(Command::DeleteToLineStart));
    assert_eq!(on(&mac, "cmd-up"), Some(Command::PreviousPrompt));
    assert_eq!(on(&mac, "cmd-down"), Some(Command::NextPrompt));
    assert_eq!(on(&mac, "cmd-pageup"), Some(Command::ScrollPageUp));
    assert_eq!(on(&mac, "cmd-home"), Some(Command::ScrollTop));
    assert_eq!(mac.label(Command::LineStart).as_deref(), Some("⌘←"));
    // Off the Mac, Ctrl+Shift+Left and Backspace are a program's.
    let linux = Keymap::defaults(Platform::Other);
    assert_eq!(on(&linux, "cmd-left"), None);
    assert_eq!(on(&linux, "cmd-backspace"), None);
    // Nor are Ctrl+Shift with the arrows, Home and End.
    for key in ["cmd-up", "cmd-down", "cmd-right", "cmd-home", "cmd-end"] {
        assert_eq!(on(&linux, key), None, "{key}");
    }
    assert_eq!(on(&linux, "cmd-alt-up"), Some(Command::PreviousPrompt));
    assert_eq!(on(&linux, "cmd-pagedown"), Some(Command::ScrollPageDown));
    assert_eq!(linux.label(Command::PreviousPrompt).as_deref(), Some("Ctrl+Shift+Alt+Up"));
}

#[test]
fn chords_parse_minus_and_named_keys() {
    let c = Chord::parse("cmd--", Platform::Mac).unwrap();
    assert_eq!(c.key, "-");
    assert!(c.cmd);
    assert_eq!(Chord::parse("cmd-shift-enter", Platform::Mac).unwrap().key, "enter");
    assert!(Chord::parse("cmd-hyper-d", Platform::Mac).is_err());
    assert!(Chord::parse("cmd-", Platform::Mac).is_err());
}

#[test]
fn no_command_or_text_takes_the_key_that_resets_the_layout() {
    let mut map = Keymap::defaults(Platform::Other);
    for value in ["\"jump\"", "\"\"", "{ send = \"x\" }"] {
        let problems = map.apply(&format!("[app]\n\"cmd-alt-escape\" = {value}\n"));
        assert!(problems.len() == 1 && problems[0].message.in_english().contains("Yori's own layout"), "{problems:?}");
    }
    assert_eq!(map.command(&Chord::parse("cmd-alt-escape", Platform::Other).unwrap()), None);
    assert!(map.apply("[app]\n\"cmd-escape\" = \"jump\"\n").is_empty());
}
