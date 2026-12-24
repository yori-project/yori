//! `languages`: a person's own pack, read as they edit it.

use super::*;

const JAPANESE: &str = "name = \"日本語\"\n\n[footer]\nproblems = \"設定ファイルに問題が{count}件あります\"\n";

fn write_japanese(app: &Smoke, text: &str) {
    std::fs::write(app.config.join("languages/ja.toml"), text).unwrap();
}

/// The person's pack is used at once and again as it changes, a file broken
/// half way keeps what it said, and taking the setting out brings English
/// back; all with no restart.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn languages() {
    let app = Smoke::with_settings("languages", Some(TWO_PROBLEMS), (960.0, 640.0), &[]);
    let s = app.until_ready();
    assert_eq!(s["footer"], "2 problems in your settings files");
    write_japanese(&app, JAPANESE);
    app.edit_settings(&format!("language = \"ja\"\n{TWO_PROBLEMS}"));
    let s = app.until("the footer in Japanese", |s| s["footer"] == "設定ファイルに問題が2件あります");
    assert_eq!(
        s["language"],
        json!({"chosen": "ja", "in_use": "ja", "name": "日本語", "own_file": true, "font": null})
    );
    app.run("window.new");
    app.until("a second window", |s| s["windows"].as_array().is_some_and(|all| all.len() == 2));
    let windows: Vec<Value> = app.state()["windows"].as_array().unwrap().iter().map(|w| w["id"].clone()).collect();
    let drawn_in_both = |words: &str| {
        for window in &windows {
            wait_until(WAIT, "the words in each window", || {
                let s = app.ask(json!({"cmd": "state", "window": window, "texts": true}));
                let texts = s["texts"].as_array().unwrap();
                let drawn = |text: &Value| {
                    text["message"] == "footer.problems"
                        && words.starts_with(text["text"].as_str().unwrap().trim_end_matches('…'))
                };
                if texts.iter().any(drawn) { Ok(()) } else { Err(Seen(format!("{texts:?}"))) }
            });
        }
    };
    drawn_in_both("設定ファイルに問題が2件あります");

    write_japanese(&app, &JAPANESE.replace("問題が", "誤りが"));
    app.until("the words as edited", |s| s["footer"] == "設定ファイルに誤りが2件あります");
    drawn_in_both("設定ファイルに誤りが2件あります");
    write_japanese(&app, "name = \"日本");
    let s = app.until("a third problem", |s| problems(s).len() == 3);
    assert_eq!(s["footer"], "設定ファイルに誤りが3件あります", "what the file said stays");
    write_japanese(&app, JAPANESE);
    app.until("the file repaired in place", |s| s["footer"] == "設定ファイルに問題が2件あります");

    app.run("settings.open");
    write_japanese(&app, &format!("{JAPANESE}\n[commands]\nsettings = \"せってい\"\n"));
    let titled = |s: &Value, title: &str| s["windows"].as_array().unwrap().iter().any(|w| w["title"] == title);
    app.until("a window titled in Japanese", |s| titled(s, "せってい"));

    app.edit_settings(TWO_PROBLEMS);
    app.until("the window titled in English", |s| titled(s, "Settings"));
    let s = app.until("English again", |s| s["footer"] == "2 problems in your settings files");
    assert_eq!(s["language"]["chosen"], "en");
}
