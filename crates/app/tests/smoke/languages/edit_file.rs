//! `language_edit_file`: "Edit language file" from Settings.

use super::*;
use crate::part2::EDITOR_CATALOG;

/// The row's button makes the file and says where it is when the editor
/// chosen isn't here, in the language made for tests as in English; with none
/// chosen and none here, the system's opener is asked for (only counted); the
/// row's own words come from a pack.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn language_edit_file() {
    // One that isn't there, whatever is installed here: never a real editor.
    const EDITOR: &str = "editor = \"yori-fake-editor\"\n";
    let mut app = Smoke::build("language_edit_file", Some(EDITOR), (1280.0, 900.0), &[], false, false);
    std::fs::write(app.root.join("catalog.toml"), EDITOR_CATALOG).unwrap();
    let catalog = app.root.join("catalog.toml").display().to_string();
    app.set_env("YORI_TEST_CATALOG", &catalog);
    app.launch();
    app.until_ready();
    app.run("settings.open");
    app.click_button("Edit language file");
    let file = app.config.join("languages/en.toml");
    let shown = file.display().to_string();
    app.until("where the file is", |s| s["footer"].as_str().is_some_and(|said| said.contains(&shown)));
    let made = std::fs::read_to_string(&file).unwrap();
    assert!(made.contains("# settings = \"Settings\"\n"), "{made}");
    app.keep_shot("english");

    app.edit_settings(&format!("{EDITOR}language = \"qps-Ploc\"\n"));
    app.until("the test language", |s| s["language"]["in_use"] == "qps-Ploc");
    let texts = all_texts(&app);
    for message in ["settings.language_file", "settings.language_file_help", "settings.edit"] {
        assert!(texts.iter().any(|text| text["message"] == message), "{message} isn't drawn: {texts:?}");
    }
    click_message(&app, "commands.edit_language_file");
    let theirs = app.config.join("languages/qps-Ploc.toml");
    app.until("the test language's file said", |s| {
        s["footer"].as_str().is_some_and(|said| said.starts_with('⟦') && said.contains(&theirs.display().to_string()))
    });
    app.keep_shot("test-language");

    app.edit_settings("");
    app.until("no editor chosen, in English", |s| s["language"]["in_use"] == "en");
    app.click_button("Edit language file");
    app.until("the system asked to open it", |s| s["links"]["last"] == shown && s["footer"].is_null());
}
