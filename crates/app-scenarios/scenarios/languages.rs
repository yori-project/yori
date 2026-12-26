//! The app's language: English unless one is chosen, and Japanese.

mod japanese_font;
mod only_packs;

use crate::prelude::*;

pub(super) use japanese_font::JAPANESE_WAITS_FOR_ITS_FONT_WHERE_THE_SYSTEM_HAS_NONE;
pub(super) use only_packs::EVERY_WORD_YORI_SAYS_IS_FROM_A_LANGUAGE_PACK;

/// S-196: a new home is in English under a Japanese system locale; picking 日本語 changes every open window at once, a notice already showing too, and it is still Japanese after a restart.
// Alice's laptop runs in Japanese, and her Yori opens in English. With two
// windows open and the footer saying her settings file has two mistakes,
// she picks 日本語 in Settings: both windows are in Japanese, the notice
// too, with no restart. She quits Yori and opens it again, and it is
// still in Japanese.
#[scenario(id = "S-196", tags = ["app"])]
async fn picking_japanese_changes_every_window_at_once_and_lasts(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.has_a_system_in("ja_JP.UTF-8")?;
    alice.opens_app().await?;
    alice.sees_that("sees Yori in English", |s| s["language"]["in_use"] == "en").await?;
    alice.does("window.new", &[]).await?;
    alice.leaves_two_mistakes_in_the_settings().await?;
    alice.sees_that("sees the notice", |s| s["footer"] == "2 problems in your settings files").await?;
    alice.sees_in_every_window(2, "Settings").await?;
    alice.does("settings.open", &[]).await?;
    alice.sees_button("Language: 日本語 (ja)").await?;
    alice.clicks("Language: 日本語 (ja)").await?;
    alice.sees_in_every_window(2, "設定").await?;
    alice.sees_that("sees the notice in Japanese", |s| s["footer"] == "設定ファイルに2件の問題があります").await?;
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.sees_that("sees Yori still in Japanese", |s| s["language"]["in_use"] == "ja").await?;
    alice.sees_in_every_window(2, "設定").await?;
    Ok(())
}

/// S-195: in Japanese, Jump anywhere finds "Split right" by its Japanese title, by "split" and by its id.
// Alice's Yori is in Japanese. She opens Jump anywhere and types part of the
// command's Japanese title, then its English one, then its id: each time the
// list has the command, by its Japanese title.
#[scenario(id = "S-195", tags = ["app"])]
async fn jump_anywhere_finds_a_command_in_japanese_english_and_by_its_id(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sets_setting("language", "ja").await?;
    for typed in ["右に分", "split", "pane.split-right"] {
        alice.does("jump", &[]).await?;
        alice.types_in_jump(typed).await?;
        alice
            .sees_that("finds 右に分割", |s| {
                s["jump"]["items"].as_array().is_some_and(|all| all.iter().any(|item| item["title"] == "右に分割"))
            })
            .await?;
        alice.presses("Escape").await?;
        alice.sees_that("sees Jump anywhere closed", |s| s["jump"].is_null()).await?;
    }
    Ok(())
}

/// S-200: a new language's file, made and opened by "Edit language file", appears in Settings and shows as it is saved; a text it lacks is in English; a bad line is reported with its number and the rest applies; one line in `ja.toml` changes that text alone.
// Alice makes an empty fr.toml and picks it in Settings. "Edit" fills it with
// every text and opens it in her editor. She takes the "# " off two lines
// and translates them: both show at once, and what she left is in English.
// A line Yori can't use is reported with its number, and the rest stays.
// Then one line in ja.toml, under Japanese, changes that text and no other.
#[scenario(id = "S-200", tags = ["app"])]
async fn a_language_is_added_and_edited_from_settings(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.does("settings.open", &[]).await?;
    let made = starts_a_french_file(&alice).await?;
    let translated = translates_two_texts(&alice, &made).await?;
    writes_a_line_yori_cant_use(&alice, &translated).await?;
    alice.saves_language_file("fr", &translated).await?;
    changes_one_japanese_text(&alice).await
}

/// From an empty file, chosen in Settings: what "Edit" put in it.
async fn starts_a_french_file(alice: &Person) -> Result<String> {
    alice.saves_language_file("fr", "").await?;
    alice.sees_button("Language: fr (fr)").await?;
    alice.clicks("Language: fr (fr)").await?;
    alice.sees_that("sees the language chosen", |s| s["language"]["chosen"] == "fr").await?;
    let found = |s: &serde_json::Value| {
        let installed = s["sidebar"]["machines"][0]["installed"].as_array();
        installed.is_some_and(|all| all.iter().any(|program| program == "yori-fake-editor"))
    };
    alice.sees_that("sees her editor found", found).await?;
    alice.clicks("Edit language file").await?;
    alice.sees_language_file_open("fr").await
}

/// The language's name and Settings' title, out of their comments in `made`:
/// the file as it then is.
async fn translates_two_texts(alice: &Person, made: &str) -> Result<String> {
    let translated = made.replacen("# name = \"fr\"", "name = \"Français\"", 1).replacen(
        "# settings = \"Settings\"",
        "settings = \"Réglages\"",
        1,
    );
    alice.saves_language_file("fr", &translated).await?;
    alice.sees_button("Language: Français (fr) · your file").await?;
    alice.sees_that("sees Settings titled in French", |s| titled(s, "Réglages")).await?;
    alice.sees_button("Edit language file").await?;
    alice.sees_that("sees no problem", |s| s["problems"].as_array().is_some_and(Vec::is_empty)).await?;
    Ok(translated)
}

/// A line with a value the English hasn't, in a file otherwise `translated`.
async fn writes_a_line_yori_cant_use(alice: &Person, translated: &str) -> Result<()> {
    let bad = translated.replacen("# jump = \"Jump anywhere\"", "jump = \"Aller {partout}\"", 1);
    let line = bad.lines().position(|line| line.starts_with("jump = ")).expect("the bad line") + 1;
    alice.saves_language_file("fr", &bad).await?;
    alice.sees_that("sees the bad line alone reported", move |s| reports_only_line(s, line)).await?;
    alice.sees_that("sees the rest still in French", |s| titled(s, "Réglages")).await
}

/// One line of her own in `ja.toml`, over Yori's Japanese.
async fn changes_one_japanese_text(alice: &Person) -> Result<()> {
    alice.clicks("Language: 日本語 (ja)").await?;
    alice.sees_that("sees Settings titled in Japanese", |s| titled(s, "設定")).await?;
    alice.sees_button("言語ファイルを編集").await?;
    alice.saves_language_file("ja", "[commands]\nsettings = \"せってい\"\n").await?;
    alice.sees_that("sees that text changed", |s| titled(s, "せってい")).await?;
    alice.sees_button("言語ファイルを編集").await
}

/// Whether the one problem is on `line` of the French file.
fn reports_only_line(s: &serde_json::Value, line: usize) -> bool {
    let Some([why]) = s["problems"].as_array().map(Vec::as_slice) else { return false };
    let why = why.as_str().unwrap_or_default();
    why.starts_with("languages/fr.toml") && why.contains(&format!("line {line}"))
}

/// Whether the window's title is `title`.
fn titled(s: &serde_json::Value, title: &str) -> bool {
    s["windows"][0]["title"] == title
}
