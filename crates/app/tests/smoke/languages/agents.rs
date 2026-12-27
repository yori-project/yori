//! `test_language_agents`: the Agents view, listing nothing and an agent in
//! each state, one of them notifying, in the language made for tests.
//!
//! `test_language_history`: a session's history tab, in the same language.
//!
//! `test_language_quick_start`: each step of the quick start guide.

use super::files::{SETTINGS, assert_files};
use super::*;

/// An app in the language made for tests, with the stand-in agent on its
/// `PATH` and in its catalog; the stand-in's path.
fn with_stand_in(name: &'static str) -> (Smoke, String) {
    let (mut app, fake) = Smoke::with_stand_in_unlaunched(name, (1280.0, 900.0));
    app.edit_settings(SETTINGS.unwrap());
    app.launch();
    app.until_ready();
    (app, fake)
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_agents() {
    let (mut app, fake) = with_stand_in("test_language_agents");
    app.run("agents.view");
    app.until("no agents", |s| s["agents_view"]["empty"].as_str().is_some_and(|empty| empty.starts_with('⟦')));
    assert_files(&app);
    app.agent_in(&fake, "api", &["ask permission"]);
    app.agent_in(&fake, "web", &["title Refactor", "slow 600", "work"]);
    app.agent_in(&fake, "docs", &["title Notes"]);
    app.until("three agents in their states", |s| {
        let groups = s["agents_view"]["groups"].as_array().cloned().unwrap_or_default();
        groups.iter().map(|group| group["group"].as_str().unwrap()).collect::<Vec<_>>()
            == ["needs you", "working", "idle"]
    });
    assert_files(&app);
    let s = app.until("told that one needs you", |s| s["notifications"]["showing"][0]["title"].is_string());
    let (note, machine) = (&s["notifications"]["showing"][0], app.local_name());
    let place = note["body"].as_str().unwrap().lines().last().unwrap().to_string();
    assert!(note["title"].as_str().unwrap().starts_with('⟦'), "{note}");
    assert!(place.starts_with('⟦') && place.contains(&machine), "{note}");
    click_message(&app, "agents.by_machine");
    app.until("by machine", |s| s["agents_view"]["order"] == "machine");
    assert_files(&app);
    click_message(&app, "agents.mine_only");
    app.until("mine only", |s| s["agents_view"]["mine_only"] == true);
    assert_files(&app);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_history() {
    let app = Smoke::with_settings("test_language_history", SETTINGS, (1280.0, 900.0), &[]);
    app.until_ready();
    app.run("tab.new");
    app.until("a second shell at its prompt", |s| {
        let at_prompt = |pane: &Value| pane["rows"][0].as_str().is_some_and(|row| row.starts_with('$'));
        s["tabs"].as_array().is_some_and(|all| all.len() == 2) && focused(s).is_some_and(at_prompt)
    });
    app.type_text("exit 3");
    app.key("enter");
    app.until("it ended", |s| focused(s).is_some_and(|pane| pane["note"].is_string()));
    app.run("session.history");
    let s = app.until("its start and its end", |s| {
        let entries = s["history"]["entries"].as_array().cloned().unwrap_or_default();
        s["history"]["loading"] == false && entries.len() >= 3
    });
    let texts = texts_from(&app, "history.title");
    let drawn = |message: &str| texts.iter().any(|text| text["message"] == message);
    assert!(["dates.date", "history.ended_with", "history.machine_line"].into_iter().all(drawn), "{texts:?}");
    let history = &s["history"];
    let of_history = values_of(history, &["name", "initials", "time", "machine_name", "session_name"]);
    let planted = [names_in(&s), of_history].concat();
    let inner: Vec<String> = texts
        .iter()
        .flat_map(parts)
        .filter_map(|part| part["text"].as_str())
        .filter(|words| known_in_history(words, history))
        .map(str::to_string)
        .collect();
    assert_words_from_packs(&texts, &borrowed(&[planted, inner].concat()));
}

/// Whether `words` is a terminal's address in `history`'s session, or a
/// day's or an exit's number.
fn known_in_history(words: &str, history: &Value) -> bool {
    let session = history["session_name"].as_str().unwrap();
    let number = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_digit());
    number(words) || words.strip_prefix(session).and_then(|rest| rest.strip_prefix('/')).is_some_and(number)
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_quick_start() {
    let (app, _) = with_stand_in("test_language_quick_start");
    app.run("quick-start.open");
    app.until("the first step", |s| s["quick_start"]["step"] == "connect");
    assert_guide(&app);
    for step in ["folders", "pins", "groups", "quick-actions", "quick-agent"] {
        click_message(&app, "words.next");
        app.until(step, |s| s["quick_start"]["step"] == step);
        if step == "quick-agent" {
            app.until("the installed agent", |s| s["quick_start"]["selected_agent"] == "yori-fake-agent");
        }
        assert_guide(&app);
    }
    let me = app.local_name();
    let folder = app.h().join("notes");
    std::fs::create_dir_all(&folder).unwrap();
    app.run_with("pin.add", &[&me, "notes"]);
    for step in ["quick-actions", "groups", "pins", "folders"] {
        click_message(&app, "words.back");
        app.until(step, |s| s["quick_start"]["step"] == step);
        if step == "folders" {
            click_message(&app, "quick_start.show_folders");
            app.until("the folders shown", |s| s["sidebar"]["files"].as_array().is_some_and(|all| !all.is_empty()));
        }
        assert_guide(&app);
    }
}

/// The guide's card, from how far along it is on: its own words, and the
/// names its diagram and its list of agents show.
fn assert_guide(app: &Smoke) {
    let texts = texts_from(app, "quick_start.progress");
    let names = [
        "1",
        "2",
        "3",
        "4",
        "5",
        "6",
        "api",
        "web",
        "product",
        "yori-fake-agent",
        "Y",
        "English",
        "en",
        "日本語",
        "ja",
    ];
    assert_words_from_packs(&texts, &names);
}
