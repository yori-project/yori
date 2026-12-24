//! `language_choosing`: the languages Settings and the quick start offer.

use super::*;

/// What `s` offers to click that sets the language, by its label.
fn offered(s: &Value) -> Vec<String> {
    let labels = s["buttons"].as_array().into_iter().flatten().filter_map(|b| b["label"].as_str());
    labels
        .filter(|label| label.contains("(en)") || label.contains("(ja)") || label.contains("(fr)"))
        .map(str::to_string)
        .collect()
}

/// Each language shows its tag, and that a file of the person's changes it, so
/// a file calling itself by another's name doesn't pass for it. A click
/// changes every word at once, in Settings as on the quick start's first card.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn language_choosing() {
    let app = Smoke::with_settings("language_choosing", None, (1280.0, 900.0), &[]);
    app.until_ready();
    std::fs::write(app.config.join("languages/fr.toml"), "name = \"日本語\"\n").unwrap();
    app.run("settings.open");
    let all = ["Language: English (en)", "Language: 日本語 (ja)", "Language: 日本語 (fr) · your file"];
    app.until("the three languages", |s| offered(s) == all);
    app.keep_shot("settings-in-english");
    app.click_button("Language: 日本語 (ja)");
    let s = app.until("Settings in Japanese", |s| s["language"]["in_use"] == "ja");
    assert_eq!(s["language"]["own_file"], false);
    let all = ["言語：English (en)", "言語：日本語 (ja)", "言語：日本語 (fr) · 自分のファイル"];
    app.until("the row in Japanese", |s| offered(s) == all);
    app.keep_shot("settings-in-japanese");

    app.run("quick-start.open");
    let on_card = ["English (en)", "日本語 (ja)", "日本語 (fr) · 自分のファイル"];
    app.until("the languages on the first card", |s| offered(s).ends_with(&on_card.map(str::to_string)));
    app.keep_shot("quick-start-in-japanese");
    let rect_of = |s: &Value| {
        let buttons = s["buttons"].as_array().unwrap();
        buttons.iter().find(|b| b["label"] == "English (en)").map(|b| b["rect"].clone())
    };
    app.click_rect(&rect_of(&app.state()).expect("English on the card"));
    let s = app.until("English again", |s| s["language"]["in_use"] == "en");
    assert_eq!(s["quick_start"]["step"], "connect", "the card stays");
}
