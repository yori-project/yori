//! The smoke checks of the app's languages: `languages`, a person's own pack
//! read as they edit it, and `test_language`, in which every word the
//! footer draws must come from a pack.

use super::*;

const JAPANESE: &str = "name = \"日本語\"\n\n[footer]\nproblems = \"設定ファイルに問題が{count}件あります\"\n";
/// Two lines Yori doesn't know: two problems for the footer to count.
const TWO_PROBLEMS: &str = "nothing_a = 1\nnothing_b = 1\n";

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
    assert_eq!(s["language"], json!({"chosen": "ja", "name": "日本語", "own_file": true}));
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

    app.edit_settings(TWO_PROBLEMS);
    let s = app.until("English again", |s| s["footer"] == "2 problems in your settings files");
    assert_eq!(s["language"]["chosen"], "en");
}

/// The footer, with something to say and without, in the language made from
/// English for tests.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language() {
    let app = Smoke::with_settings("test_language", Some("language = \"qps-Ploc\"\n"), (960.0, 640.0), &[]);
    app.until_ready();
    let s = app.state();
    let name = s["sidebar"]["machine"]["name"].as_str().expect("this machine's name").to_string();
    let planted = [&yori_app::model::presence::two_initials(&name), "Yori", &format!("v{}", env!("CARGO_PKG_VERSION"))];
    assert_words_from_packs(&footer_texts(&app), &planted);
    app.edit_settings(&format!("language = \"qps-Ploc\"\n{TWO_PROBLEMS}"));
    app.until("the problems", |s| s["footer"].as_str().is_some_and(|f| f.starts_with('⟦')));
    let texts = footer_texts(&app);
    assert!(texts.iter().any(|text| text["message"] == "footer.problems"), "{texts:?}");
    assert_words_from_packs(&texts, &planted);
}

/// Every text drawn level with the settings button and left of it: the
/// footer's.
fn footer_texts(app: &Smoke) -> Vec<Value> {
    let s = app.ask(json!({"cmd": "state", "texts": true}));
    let buttons = s["buttons"].as_array().unwrap();
    let settings = buttons.iter().find(|b| b["message"] == "footer.settings").expect("found by its message");
    let (right, top, _, height) = rect(&settings["rect"]);
    let texts = s["texts"].as_array().expect("a harness build lists its texts");
    let footer: Vec<Value> = texts
        .iter()
        .filter(|text| {
            let (x, y, _, h) = rect(&text["rect"]);
            let middle = y + h / 2.0;
            x < right && middle > top && middle < top + height
        })
        .cloned()
        .collect();
    assert!(footer.len() >= 2, "the avatar's initials and the status: {footer:?}");
    footer
}

/// `text` and, all the way down, the values put into it.
fn parts(text: &Value) -> Vec<&Value> {
    let values = text["values"].as_array().into_iter().flatten().flat_map(parts);
    std::iter::once(text).chain(values).collect()
}

/// Every word of `texts` is a pack's, or one of `planted`: names and numbers
/// the same in every language.
fn assert_words_from_packs(texts: &[Value], planted: &[&str]) {
    for text in texts {
        for part in parts(text) {
            assert_ne!(part["from"], "unmoved", "English still in the code: {text}");
            let words = part["text"].as_str().unwrap();
            assert!(part["from"] != "theirs" || planted.contains(&words), "nobody's words: {part}");
        }
        assert!(text["cut"] == false || text["tooltip"] == true, "cut, and nothing says the rest: {text}");
    }
    for (n, one) in texts.iter().enumerate() {
        for other in &texts[n + 1..] {
            assert!(!overlap(one, other), "{one} is drawn over {other}");
        }
    }
}

fn overlap(one: &Value, other: &Value) -> bool {
    let (a, b) = (rect(&one["rect"]), rect(&other["rect"]));
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}
