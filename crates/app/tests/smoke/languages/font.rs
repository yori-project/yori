//! `test_language_font`: a language whose region this system has no font for,
//! with a server on this machine in place of the font's publisher.

use super::*;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const FONT: &[u8] = include_bytes!("../../fixtures/fonts/variable-japanese.ttf");
/// Every letter of it is one the font has.
const JAPANESE: &str = "name = \"日本語\"\nfont_region = \"JP\"\n\n[footer]\nproblems = \"直、骨{count}\"\n";

/// Serve the font from an address of this machine: whole, once `online`.
fn publisher(online: Arc<AtomicBool>) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for asked in server.incoming() {
            let mut asked = asked.unwrap();
            if !online.load(Ordering::SeqCst) {
                continue;
            }
            // Its request, which is one small read.
            let _ = asked.read(&mut [0; 4096]);
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", FONT.len());
            let _ = asked.write_all(&[head.as_bytes(), FONT].concat());
        }
    });
    address
}

/// The app stays in English and asks; a no puts the setting back; a download
/// that fails says why and asks again; one that works shows the language at
/// once, and at the next launch with nothing asked.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_font() {
    let online = Arc::new(AtomicBool::new(false));
    let publisher = publisher(online.clone());
    let extra = [("YORI_TEST_FONTS", publisher.as_str())];
    let mut app = Smoke::with_settings("test_language_font", Some(TWO_PROBLEMS), (960.0, 640.0), &extra);
    app.until_ready();
    std::fs::write(app.config.join("languages/ja.toml"), JAPANESE).unwrap();
    let choose = |app: &Smoke| app.edit_settings(&format!("language = \"ja\"\n{TWO_PROBLEMS}"));
    let asked = |s: &Value| s["prompt"]["confirm"] == "Download";

    choose(&app);
    let s = app.until("asked about the font", asked);
    assert_eq!(s["language"]["chosen"], "ja");
    assert_eq!((&s["language"]["in_use"], &s["language"]["font"]), (&json!("en"), &json!("asking")));
    assert_eq!(s["footer"], "2 problems in your settings files", "English while it waits");
    let text = s["prompt"]["text"].as_str().unwrap();
    assert!(text.starts_with("日本語 needs a font this system doesn't have."), "{text}");
    app.keep_shot("language-font-asked");
    app.key("escape");
    app.until("English chosen again", |s| s["language"]["chosen"] == "en" && s["prompt"].is_null());
    let settings = std::fs::read_to_string(app.config.join("settings.toml")).unwrap();
    assert!(!settings.contains("\"ja\""), "{settings}");

    choose(&app);
    app.until("asked again", asked);
    app.key("enter");
    let failed = |s: &Value| s["prompt"]["text"].as_str().is_some_and(|text| text.starts_with("The download failed."));
    let s = app.until("why it failed", failed);
    assert_eq!(s["language"]["in_use"], "en");
    assert!(!app.app_home.join("fonts").exists(), "nothing kept");

    let english = "[footer]\nproblems = { one = \"{count} mistake\", other = \"{count} mistakes\" }\n";
    std::fs::write(app.config.join("languages/en.toml"), english).unwrap();
    app.until("the person's own English while Japanese waits", |s| s["footer"] == "2 mistakes" && asked(s));

    online.store(true, Ordering::SeqCst);
    app.key("enter");
    let in_japanese = |s: &Value| s["language"]["in_use"] == "ja" && s["footer"] == "直、骨2";
    let s = app.until("the footer in Japanese", in_japanese);
    assert!(s["prompt"].is_null() && s["language"]["font"].is_null(), "{}", s["language"]);
    drawn_from_the_font(&app);

    online.store(false, Ordering::SeqCst);
    app.quit();
    app.launch();
    let s = app.until("still in Japanese", in_japanese);
    assert!(s["prompt"].is_null(), "{}", s["prompt"]);
    drawn_from_the_font(&app);
}

/// The app's Japanese is drawn from the font just fetched, none of it as the
/// missing-glyph box.
fn drawn_from_the_font(app: &Smoke) {
    let s = app.until("the font in use", |s| {
        s["fonts"]["fallbacks"].as_array().is_some_and(|all| all.contains(&json!("Yori Test Sans JP")))
    });
    let uncovered = s["fonts"]["uncovered"].as_array().unwrap();
    assert!(!uncovered.iter().any(|c| ["直", "、", "骨"].contains(&c.as_str().unwrap())), "{uncovered:?}");
}
