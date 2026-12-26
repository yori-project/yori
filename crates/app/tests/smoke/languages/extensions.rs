//! `test_language_extensions`: the extensions' list, one's page, its review
//! and the panel beside the panes, in the language made for tests.

use super::files::SETTINGS;
use super::*;

const NOTEBOOK: &str = "https://github.com/yori-project/yori-notebook-plugin";

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_extensions() {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    let extra = [("YORI_TEST_PANEL", fixtures)];
    let app = Smoke::with_settings("test_language_extensions", SETTINGS, (1280.0, 900.0), &extra);
    app.until_ready();
    app.input(json!([{"type": "focus", "focused": true}]));
    publish(&app, "listed");
    app.run("extensions.open");
    until_offered(&app, "extensions.discover");
    assert_extensions(&app);
    for tab in ["extensions.installed", "extensions.updates"] {
        click_message(&app, tab);
        assert_extensions(&app);
    }
    page_and_report(&app);

    publish(&app, "approved");
    from_url(&app);
    until_offered(&app, "extensions.install_approved");
    assert_extensions(&app);
    allow_all(&app);
    assert_extensions(&app);
    click_message(&app, "extensions.install_approved");
    app.until("the extension beside the panes", |s| s["panel"]["turn"] == 0);
    beside_the_panes(&app);
}

/// The page of the one listed, its screenshot large, and the report on it.
fn page_and_report(app: &Smoke) {
    click_message(app, "extensions.discover");
    let named = |s: &Value| s["buttons"].as_array().unwrap().iter().find(|b| b["label"] == "Notebook").cloned();
    let s = app.until("the extension listed", |s| named(s).is_some());
    assert_extensions(app);
    app.click_rect(&named(&s).unwrap()["rect"]);
    until_offered(app, "extensions.report");
    assert_extensions(app);
    click_message(app, "extensions.screenshot");
    until_offered(app, "extensions.close_screenshot");
    app.key("escape");
    click_message(app, "extensions.report");
    until_offered(app, "extensions.open_issue");
    assert_extensions(app);
    click_message(app, "extensions.security");
    assert_extensions(app);
    app.key("escape");
    until_offered(app, "extensions.report");
    app.key("escape");
}

fn from_url(app: &Smoke) {
    click_message(app, "extensions.refresh");
    click_message(app, "extensions.install_from_url");
    until_offered(app, "extensions.review_release");
    assert_extensions(app);
    app.type_text("nowhere");
    click_message(app, "extensions.review_release");
    app.until("told what to enter", |_| all_texts(app).iter().any(|text| text["message"] == "extensions.enter_url"));
    assert_extensions(app);
    for _ in "nowhere".chars() {
        app.key("backspace");
    }
    app.type_text(NOTEBOOK);
    click_message(app, "extensions.review_release");
}

fn allow_all(app: &Smoke) {
    while offered(&app.state(), "extensions.allow") {
        click_message(app, "extensions.allow");
    }
}

/// The running extension's own window: what it may do, what is shared with
/// it, and the question before it is removed.
fn beside_the_panes(app: &Smoke) {
    assert_extensions(app);
    click_message(app, "extensions.access");
    until_offered(app, "extensions.share");
    assert_extensions(app);
    click_message(app, "extensions.share");
    until_offered(app, "extensions.confirm_send");
    assert_extensions(app);
    click_message(app, "words.back");
    click_message(app, "words.remove");
    until_offered(app, "extensions.confirm_removal");
    assert_extensions(app);
}

fn offered(s: &Value, message: &str) -> bool {
    s["buttons"].as_array().into_iter().flatten().any(|b| b["message"] == message)
}

fn until_offered(app: &Smoke, message: &str) {
    app.until(message, |s| offered(s, message));
}

/// Make the fixture catalog `name` the one the app fetches.
fn publish(app: &Smoke, name: &str) {
    for (from, to) in [("approvals", "response"), ("catalog", "catalog")] {
        let bytes = std::fs::read(registry(name).join(format!("{from}.json"))).unwrap();
        std::fs::write(app.app_home.join(format!("test-{to}.json")), bytes).unwrap();
    }
}

fn registry(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/registry").join(name)
}

/// The window's words are Yori's own, or the publisher's or the extension's.
fn assert_extensions(app: &Smoke) {
    let texts = all_texts(app);
    let state = app.state();
    let catalog = std::fs::read_to_string(registry("approved").join("catalog.json")).unwrap();
    let catalog: Value = serde_json::from_str(&catalog).unwrap();
    let mut written = strings_in(&catalog);
    written.extend(strings_in(&state["panel"]));
    written.extend([NOTEBOOK, "nowhere", "github.com/yori-project/plugins", "•", "1", "0"].map(str::to_string));
    // What is shared comes from the terminal of these ids.
    let ids =
        |pane: &Value| ["id", "machine", "terminal"].map(|key| pane[key].as_str().unwrap_or_default()).join(" · ");
    written.extend(state["panes"].as_array().unwrap().iter().map(ids));
    let mut planted = names_in(&state);
    planted.extend(state["settings"]["file"].as_str().map(str::to_string));
    for part in texts.iter().flat_map(parts).filter(|part| part["from"] == "theirs") {
        let words = part["text"].as_str().unwrap();
        let hash = words.len() == 32 && words.bytes().all(|b| b.is_ascii_hexdigit());
        if hash || written.iter().any(|all| all.contains(words)) {
            planted.push(words.to_string());
        }
    }
    assert_words_from_packs(&texts, &borrowed(&planted));
}

fn strings_in(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(all) => all.iter().flat_map(strings_in).collect(),
        Value::Object(all) => all.values().flat_map(strings_in).collect(),
        _ => Vec::new(),
    }
}
