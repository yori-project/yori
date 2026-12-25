//! Snippets in the real app: the exact bytes a program reads when one runs
//! (`snippet_bytes`), and the form in Settings taking keys, a paste and an
//! input method's text, in a wide window and a narrow one (`snippet_form`).

use super::*;
use yori_automation::state::button;

/// The longest command there may be: one 64 KiB piece of input, less the
/// marks around a paste and Enter.
const LONGEST: usize = 64 * 1024 - 13;

/// Leave `text` as `app`'s `snippets.toml`, and wait until its `n` snippets
/// are read.
fn has_snippets(app: &Smoke, text: &str, n: usize) {
    std::fs::write(app.config.join("snippets.toml"), text).unwrap();
    app.until("the snippets read", |s| s["snippets"]["items"].as_array().is_some_and(|i| i.len() == n));
}

/// A program reads a snippet as its command and one Enter, the whole of it
/// inside one pair of paste marks where it asks for them, up to the longest
/// there may be.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn snippet_bytes() {
    let app = Smoke::new("snippet-bytes");
    app.until_ready();
    let longest = "x".repeat(LONGEST);
    let file = format!(
        "[[snippet]]\nid = \"one\"\nname = \"One\"\ncommand = \"echo é 'hi'\"\n\n\
         [[snippet]]\nid = \"two\"\nname = \"Two\"\ncommand = \"\"\"\nif true; then\n\techo hi\nfi\"\"\"\n\n\
         [[snippet]]\nid = \"longest\"\nname = \"Longest\"\ncommand = \"{longest}\"\n"
    );
    has_snippets(&app, &file, 3);
    let read = |setup: &str, id: &str, want: &str| {
        let got = app.bytes_read(setup, want.len(), || {
            let r = app.try_run("snippet.run", &[id]);
            assert_eq!(r["ok"], true, "{r}");
        });
        assert!(got == want.as_bytes(), "{id}: read {} bytes: {}", got.len(), hex(&got[..got.len().min(64)]));
    };
    let marks = "\\033[?2004h";
    read("", "one", "echo é 'hi'\r");
    read(marks, "one", "\x1b[200~echo é 'hi'\x1b[201~\r");
    read(marks, "two", "\x1b[200~if true; then\n\techo hi\nfi\x1b[201~\r");
    read(marks, "longest", &format!("\x1b[200~{longest}\x1b[201~\r"));
    // With no marks its lines would run one by one: nothing is sent.
    let refused = app.try_run("snippet.run", &["two"]);
    assert!(refused["error"].as_str().is_some_and(|e| e.contains("several lines")), "{refused}");
}

/// What the form's fields say.
fn form_says(s: &Value, name: &str, command: &str) -> bool {
    let form = &s["snippets"]["form"];
    form["name"] == name && form["command"] == command
}

/// The form open on a new snippet, in Settings.
fn opens_the_form(app: &Smoke) {
    app.key("cmd-,");
    if button(&app.state(), "Settings: Snippets").is_none() {
        // Narrow: the sections are the button's menu.
        app.click_button("Settings section: ");
    }
    app.until("the Snippets section to pick", |s| button(s, "Settings: Snippets").is_some());
    app.click_button("Settings: Snippets");
    app.until("the section", |s| button(s, "New snippet").is_some());
    app.click_button("New snippet");
    app.until("the form", |s| s["snippets"]["form"]["rects"]["command"].is_object());
}

/// Tab, once for each of `controls`, which has the keys after it.
fn tab_to(app: &Smoke, controls: &[&str]) {
    for control in controls {
        app.key("tab");
        app.until(control, |s| s["snippets"]["form"]["field"] == *control);
    }
}

/// From Command back to Target, whose list opens, moves and picks by its keys
/// and lets nothing typed or composed through to a field; then the switch it
/// brings, turned on; and ⌘Enter over an open list saves, which the caller
/// checks.
fn picks_a_shell_by_its_keys(app: &Smoke, label: &str) {
    let has_keys = |control: &str| app.until(control, |s| s["snippets"]["form"]["field"] == control);
    app.key("shift-tab");
    has_keys("target");
    app.key("enter");
    let s = app.until("the list", |s| s["dropdown"]["row"] == "snippet_target");
    assert_eq!(s["dropdown"]["items"][1], "Shell", "{}", s["dropdown"]);
    app.type_text("x");
    app.input(json!([{"type": "ime", "preedit": "ㅎ"}, {"type": "ime", "commit": "한"}]));
    app.keep_shot(&format!("{label}-targets"));
    app.key("down");
    app.key("enter");
    app.until("Shell picked", |s| s["dropdown"].is_null() && s["snippets"]["form"]["target"] == "shell");
    assert!(form_says(&app.state(), "日本", "if x; then\n\techo hi"), "typed under the list");
    tab_to(app, &["new_tab"]);
    app.key("space");
    app.until("the switch on", |s| s["snippets"]["form"]["new_tab"] == true);
    app.keep_shot(&format!("{label}-shell"));
    for control in ["target", "machine"] {
        app.key("shift-tab");
        has_keys(control);
    }
    app.key("space");
    app.until("the machines", |s| s["dropdown"]["row"] == "snippet_machine");
}

/// The form takes composed text in either field and none of it before it is
/// committed; its keys move, select, undo and save; and the pane behind it
/// hears nothing.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn snippet_form() {
    for (label, window) in [("wide", (1440.0, 900.0)), ("narrow", (700.0, 640.0))] {
        let app = Smoke::with_settings("snippet-form", None, window, &[]);
        app.until_ready();
        has_snippets(&app, "[[snippet]]\nid = \"a\"\nname = \"First\"\ncommand = \"echo a\\necho b\"\n", 1);
        opens_the_form(&app);

        let compose = |text: &str| {
            app.input(json!([{"type": "ime", "preedit": text}]));
            app.until("the composition drawn", |s| s["snippets"]["form"]["marked"] == text);
            assert!(form_says(&app.state(), "", ""), "composed, not typed");
            app.key("cmd-enter");
            app.until("told to finish first", |s| s["snippets"]["form"]["error"].is_string());
            app.input(json!([{"type": "ime", "commit": "日本"}]));
            app.until("the commit", |s| form_says(s, "日本", ""));
        };
        compose("にほん");
        tab_to(&app, &["machine", "target", "command"]);
        app.input(json!([{"type": "ime", "preedit": "ㅎ"}, {"type": "ime", "commit": "한"}]));
        app.until("the command composed", |s| form_says(s, "日本", "한"));
        app.input(json!([key("backspace"), {"type": "text", "text": "if x; then"}, key("enter"), key("tab")]));
        app.type_text("echo hi");
        app.until("two lines, the tab kept", |s| form_says(s, "日本", "if x; then\n\techo hi"));
        app.keep_shot(label);

        // A word selected by a double-click, typed over, and that undone.
        let s = app.state();
        let (x, y, ..) = rect(&s["snippets"]["form"]["rects"]["command"]);
        let (cw, ch) = (s["cell"]["width"].as_f64().unwrap(), s["cell"]["height"].as_f64().unwrap());
        // On the second line, past its tab's four columns.
        app.input(json!([{"type": "pointer", "action": "double-click", "x": x + 5.5 * cw, "y": y + 1.5 * ch}]));
        app.until("the word selected", |s| s["snippets"]["form"]["selection"] == "echo");
        app.type_text("x");
        app.until("typed over", |s| form_says(s, "日本", "if x; then\n\tx hi"));
        app.key(if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" });
        app.until("undone", |s| form_says(s, "日本", "if x; then\n\techo hi"));
        picks_a_shell_by_its_keys(&app, label);
        app.key("cmd-enter");
        let s = app.until("it saved", |s| s["snippets"]["status"] == "saved" && s["snippets"]["form"].is_null());
        assert_eq!(s["snippets"]["items"][1]["name"], "日本");
        assert_eq!(s["snippets"]["items"][1]["target"], "shell");
        assert_eq!(s["snippets"]["items"][1]["new_tab"], true);
        app.keep_shot(&format!("{label}-list"));
        // Jump anywhere shows more of the one selected.
        app.key("cmd-k");
        app.type_text("First");
        app.until("the snippet found", |s| s["jump"]["items"][0]["kind"] == "snippet");
        app.keep_shot(&format!("{label}-jump"));
        app.key("escape");
    }
}

/// A paste goes whole into Command, its lines and tabs kept, and as one line
/// into Name; asked in a form since left, it goes nowhere.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn snippet_form_paste() {
    // On X11 a display of its own: no other check's window owns its clipboard.
    let app = if std::env::var_os("YORI_SMOKE_WAYLAND").is_some() {
        Smoke::new("snippet-paste")
    } else {
        Smoke::on_own_x11("snippet-paste")
    };
    app.until_ready();
    let mut owner = clipboard_owner(&app, b"for f in *; do\n\techo $f\ndone\n");
    opens_the_form(&app);
    app.key("cmd-v");
    app.until("the first line in Name", |s| form_says(s, "for f in *; do", ""));
    app.key("enter");
    app.key("cmd-v");
    app.until("every line in Command", |s| form_says(s, "for f in *; do", "for f in *; do\n\techo $f\ndone\n"));
    app.key("cmd-enter");
    let s = app.until("it saved", |s| s["snippets"]["form"].is_null());
    assert_eq!(s["snippets"]["items"][0]["command"], "for f in *; do\n\techo $f\ndone", "without its last line break");
    drop(owner.stdin.take());
    let _ = owner.wait();
}
