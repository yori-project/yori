//! `test_language_shells`: a pane's helper shells, listed and one's output, in
//! the language made for tests.
//!
//! `test_language_ending`: the questions before ending a terminal that is
//! watched, in the same language.

use super::files::{SETTINGS, assert_files, assert_over};
use super::*;

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_shells() {
    let mut app = Smoke::with_settings("test_language_shells", SETTINGS, (1280.0, 900.0), &[]);
    app.until_ready();
    start_helper(&mut app, "server", "sleep 600");
    assert_files(&app);
    start_helper(&mut app, "build", "sh -c 'exit 3'");
    click_message(&app, "words.because");
    let listed =
        |s: &Value| buttons_of(s, "shells.inspect").len() == 2 && !buttons_of(s, "shells.clear_exited_help").is_empty();
    app.until("both helpers, one exited", listed);
    assert_shells(&app);

    click_named(&app, "shells.inspect", "server");
    app.until("its output", |s| !buttons_of(s, "shells.open_help").is_empty());
    assert_shells(&app);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_ending() {
    let mut app = Smoke::with_settings("test_language_ending", SETTINGS, (1280.0, 900.0), &[]);
    app.until_ready();
    app.run("tab.new");
    let two = |s: &Value| s["tabs"].as_array().is_some_and(|all| all.len() == 2);
    let s = app.until("a second terminal", |s| two(s) && focused(s).is_some_and(|p| p["terminal"].is_string()));
    let terminal = focused(&s).unwrap()["terminal"].as_str().unwrap().to_string();
    let watching = app.watch(&terminal);
    app.until("asked before it closes", |s| {
        // Its watcher is listed a moment after it attached.
        if s["prompt"].is_null() && two(s) {
            app.run("terminal.end");
        }
        s["prompt"]["text"].as_str().is_some_and(|text| text.contains("wàtchïng"))
    });
    assert_over(&app, "words.sentences");
    app.key("escape");
    app.until("cancelled", |s| s["prompt"].is_null());
    app.run("pane.close");
    app.until("asked before the pane closes", |s| s["prompt"]["text"].is_string());
    assert_over(&app, "ending.end_it_there_too");
    drop(watching);
    app.until("nobody else on it", |_| all_texts(&app).iter().any(|text| text["message"] == "ending.nobody_on_it"));
    assert_over(&app, "ending.nobody_on_it");
}

/// Start a helper called `name` from the shell in the focused pane.
fn start_helper(app: &mut Smoke, name: &str, command: &str) {
    app.type_text(&format!("clear; '{}' run --outlive --name {name} -- {command}", yori().display()));
    app.key("enter");
    let client = app.client();
    wait_until(WAIT, "the helper started", || {
        let started = client.sessions_now().iter().any(|s| s.terminals.iter().any(|t| t.name == name));
        if started { Ok(()) } else { Err(Seen(name.to_string())) }
    });
}

fn buttons_of(s: &Value, message: &str) -> Vec<Value> {
    s["buttons"].as_array().into_iter().flatten().filter(|b| b["message"] == message).cloned().collect()
}

/// The window with the shells panel open: its own words, and the helpers'
/// names and commands, and how many run of how many.
fn assert_shells(app: &Smoke) {
    let helpers = ["1", "2", "server", "build", "sleep", "sleep 600", "sh -c exit 3"].map(str::to_string);
    let planted = [names_in(&app.state()), helpers.to_vec()].concat();
    assert_words_from_packs(&all_texts(app), &borrowed(&planted));
}
