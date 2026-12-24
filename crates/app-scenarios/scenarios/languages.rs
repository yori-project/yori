//! The app's language: English unless one is chosen, and Japanese.

use crate::prelude::*;

/// S-190: a new home is in English under a Japanese system locale; picking 日本語 changes every open window at once, a notice already showing too, and it is still Japanese after a restart.
// Alice's laptop runs in Japanese, and her Yori opens in English. With two
// windows open and the footer of each saying her settings file has a mistake,
// she picks 日本語 in Settings: both windows are in Japanese, the mistake's
// notice too, with no restart. She quits Yori and opens it again, and it is
// still in Japanese.
#[scenario(id = "S-190", tags = ["app"])]
async fn picking_japanese_changes_every_window_at_once_and_lasts(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.has_a_system_in("ja_JP.UTF-8")?;
    alice.opens_app().await?;
    alice.sees_that("sees Yori in English", |s| s["language"]["in_use"] == "en").await?;
    alice.does("window.new", &[]).await?;
    alice.leaves_a_mistake_in_the_settings().await?;
    alice.sees_in_every_window(2, "1 problem in your settings files").await?;
    alice.does("settings.open", &[]).await?;
    alice.sees_button("Language: 日本語 (ja)").await?;
    alice.clicks("Language: 日本語 (ja)").await?;
    alice.sees_in_every_window(2, "設定ファイルに1件の問題があります").await?;
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.sees_that("sees Yori still in Japanese", |s| s["language"]["in_use"] == "ja").await?;
    alice.sees_button("設定ファイルに1件の問題があります").await?;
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
