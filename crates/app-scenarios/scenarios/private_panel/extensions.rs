//! The Extensions section and its effect on a private draft.

use super::shot;
use crate::prelude::*;

pub(super) async fn check_section(alice: &Person) -> Result<()> {
    alice.does("settings.open", &[]).await?;
    alice.clicks("Settings: Extensions").await?;
    alice.sees_button("Discover").await?;
    shot(alice, "extensions").await?;
    search_and_clear(alice).await?;
    alice.clicks("Settings: Machines").await?;
    alice
        .sees_that("the catalogue leaves with its section", |s| {
            s["settings"]["section"] == "machines" && !s.to_string().contains("Search extensions")
        })
        .await?;
    reopen_in_settings(alice).await
}

async fn search_and_clear(alice: &Person) -> Result<()> {
    alice.clicks("Search extensions").await?;
    alice.presses("x").await?;
    alice.sees_button("Clear search").await?;
    alice.clicks("Clear search").await
}

async fn reopen_in_settings(alice: &Person) -> Result<()> {
    alice.does("extensions.open", &[]).await?;
    alice
        .sees_that("Extensions uses the one Settings tab", |s| {
            let Some(tabs) = s["tabs"].as_array() else { return false };
            let mut settings = tabs.iter().filter(|t| t["kind"] == "settings");
            s["settings"]["section"] == "extensions"
                && settings.next().is_some_and(|t| t["shown"] == true)
                && settings.next().is_none()
                && tabs.iter().all(|t| t["kind"] != "extensions")
        })
        .await?;
    alice.sees_button("Discover").await?;
    alice.does("pane.close", &[]).await
}

pub(super) async fn browse_with_draft(alice: &Person) -> Result<()> {
    alice.does("extensions.open", &[]).await?;
    alice.sees_button("Discover").await?;
    alice.presses("Escape").await?;
    alice
        .sees_that("browsing preserved the draft", |s| s["panel"]["components"][1]["value"] == "Sketch the garden")
        .await
}

/// Jump anywhere has the installed extension under its own name.
pub(super) async fn pick_by_name(alice: &Person) -> Result<()> {
    alice.does("jump", &[]).await?;
    for key in ["n", "o", "t", "e", "b"] {
        alice.presses(key).await?;
    }
    alice.sees_that("finds Notebook", |s| s["jump"]["items"][0]["title"] == "Notebook").await?;
    alice.presses("Enter").await
}
