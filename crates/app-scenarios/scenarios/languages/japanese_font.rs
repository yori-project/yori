//! Japanese on a Linux system that has no font for it.

use crate::prelude::*;

/// S-198: on a Linux system with no Japanese font, picking Japanese offers the font and changes the language once it is there; offline it says why and stays in English; nothing the font has is drawn as a missing-glyph box, kanji take Japanese forms, and no line starts with a closing mark.
// Alice's laptop has no Japanese font, and the font's publisher can't be
// reached. She picks 日本語: she is asked about the download, which fails and
// says why, and Yori is still in English. The publisher is back: she tries
// again, and Yori is in Japanese at once, drawn from that font, kanji a
// program writes in a terminal too.
#[scenario(id = "S-198", tags = ["app"])]
async fn japanese_waits_for_its_font_where_the_system_has_none(w: &mut World) -> Result<()> {
    let publisher = FontPublisher::starts().await?;
    let (alice, shell) = opens_yori_with_kanji_in_a_shell(w, &publisher).await?;
    picks_japanese_offline(&alice).await?;
    publisher.comes_online();
    alice.presses("Enter").await?;
    alice.sees_that("sees Yori in Japanese", |s| s["language"]["in_use"] == "ja" && s["prompt"].is_null()).await?;
    alice.sees_that("sees it drawn from the font", draws_from_the_font).await?;
    alice.sees_no_line_start_with_a_closing_mark().await?;
    alice.goes_to_the_pane_of(&shell).await?;
    alice.sees_that("sees the program's kanji from it too", a_pane_draws_from_the_font).await
}

/// Alice, whose laptop has only `publisher`'s font on offer, and the shell
/// her window shows.
async fn opens_yori_with_kanji_in_a_shell(w: &mut World, publisher: &FontPublisher) -> Result<(Person, Terminal)> {
    let laptop = w.machine("laptop").await?;
    let shell = w.person("ann").owner_on(&laptop).await?.start(&laptop, "api", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.has_no_japanese_font(publisher)?;
    alice.opens_app().await?;
    alice.opens_session(&shell).await?;
    alice.types(&shell, "echo 直骨\r").await?;
    Ok((alice, shell))
}

/// She picks 日本語 and agrees to the download, which fails.
async fn picks_japanese_offline(alice: &Person) -> Result<()> {
    alice.does("settings.open", &[]).await?;
    alice.sees_button("Language: 日本語 (ja)").await?;
    alice.clicks("Language: 日本語 (ja)").await?;
    alice
        .sees_that("is asked about the download", |s| asked(s, "日本語 needs a font this system doesn't have."))
        .await?;
    alice.presses("Enter").await?;
    alice.sees_that("is told that it failed", |s| asked(s, "The download failed.")).await?;
    alice.sees_that("sees Yori still in English", |s| s["language"]["in_use"] == "en").await
}

/// The name of the font the publisher's stand-in has.
const FAMILY: &str = "Yori Test Sans JP";

/// Whether the window asks something that starts with `words`.
fn asked(s: &serde_json::Value, words: &str) -> bool {
    s["prompt"]["text"].as_str().is_some_and(|text| text.starts_with(words))
}

/// Whether the font is in use, and none of what it has is a box.
fn draws_from_the_font(s: &serde_json::Value) -> bool {
    let listed = |key: &str| s["fonts"][key].as_array().cloned().unwrap_or_default();
    listed("fallbacks").iter().any(|font| font == FAMILY)
        && !listed("uncovered").iter().any(|c| ["あ", "ア", "直", "骨", "、"].iter().any(|has| c == has))
}

/// Whether a pane is drawn from it and the terminals' own font alone, so no
/// kanji there is another region's.
fn a_pane_draws_from_the_font(s: &serde_json::Value) -> bool {
    let from_it = |pane: &serde_json::Value| {
        let fonts = pane["drawn"]["fonts"].as_array().map(Vec::as_slice).unwrap_or_default();
        fonts.len() == 2 && fonts.contains(&s["fonts"]["mono"]) && fonts.iter().any(|font| font == FAMILY)
    };
    s["panes"].as_array().is_some_and(|all| all.iter().any(from_it))
}
