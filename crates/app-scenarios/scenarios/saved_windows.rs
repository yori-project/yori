//! The windows and tabs across an older release of the app and this one.

use crate::prelude::*;
use anyhow::Context as _;

/// `alice` quits, and opens the app she installed meanwhile.
async fn reopens(alice: &Person) -> Result<()> {
    alice.quits_app().await?;
    alice.opens_app().await
}

/// `alice` opens a tab in the window in front: the windows then.
async fn opens_a_tab(alice: &Person) -> Result<Windows> {
    let tabs = |w: &Windows| w.values().map(|tabs| tabs.len()).sum::<usize>();
    let before = tabs(&alice.windows().await?);
    alice.does("tab.new", &[]).await?;
    alice
        .sees_that("sees the new tab run", move |s| {
            let all = s["tabs"].as_array().map(Vec::as_slice).unwrap_or_default();
            all.len() == before + 1 && all.iter().all(|t| t["state"] == "running" && t["structure"].is_string())
        })
        .await?;
    alice.windows().await
}

/// S-250: windows, tabs and splits survive an older release of the app and this one, turn about, also while the older one's copy of them couldn't be written.
// Alice has three windows, one with two tabs and one of those split. She
// goes back to an older Yori: all of it is there. There she moves a tab to
// another window and closes the third. In the new Yori it is as she left it,
// with nothing to say. Then layout.json, the older one's copy, can't be
// written, which the footer says, and she opens a tab the copy lacks. The
// older Yori shows her windows as they were, and she opens a tab there. Back
// in the new one both tabs are there, each once, and the footer says what it
// did.
#[scenario(id = "S-250", tags = ["app"])]
async fn windows_and_tabs_survive_an_older_release_and_this_one_turn_about(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.leaves_the_usage_setting(UsageSetting::Off).await?;
    alice.opens_app().await?;
    alice.does("pane.split-right", &[]).await?;
    alice.sees_panes(2).await?;
    let first = alice.windows().await?.into_keys().next().context("a first window")?;
    opens_a_tab(&alice).await?;
    for windows in [2, 3] {
        alice.does("window.new", &[]).await?;
        alice
            .sees_that("sees the new window's tab run", move |s| {
                let all = s["tabs"].as_array().map(Vec::as_slice).unwrap_or_default();
                all.len() == windows + 1 && all.iter().all(|t| t["structure"].is_string())
            })
            .await?;
    }
    let made = alice.windows().await?;
    let mut others = made.keys().filter(|w| **w != first);
    let (second, third) = others.next().zip(others.next()).context("three windows")?;

    alice.installs_the_older_app().await?;
    reopens(&alice).await?;
    alice.sees_windows(&made).await?;
    alice.does("window.focus", &[&first]).await?;
    alice.does("tab.to-window", &[second]).await?;
    alice.does("window.close", &[third]).await?;
    alice.presses("Enter").await?;
    // Its session too: one still listed as she quits comes back, exited.
    let two = |of: &serde_json::Value| of.as_array().is_some_and(|all| all.len() == 2);
    alice
        .sees_that("sees two windows and their sessions", move |s| two(&s["windows"]) && two(&s["sidebar"]["sessions"]))
        .await?;
    let changed = alice.windows().await?;

    alice.installs_this_app().await?;
    reopens(&alice).await?;
    alice.sees_windows(&changed).await?;
    alice.sees_that("sees nothing said", |s| s["footer"].is_null()).await?;

    alice.layout_copy_can_be_written(false).await?;
    let ahead = opens_a_tab(&alice).await?;
    let behind = "layout.json couldn't be written, so an older Yori would show your windows as they were at ";
    alice.sees_that("sees that the copy is behind", |s| said(s, behind)).await?;
    alice.installs_the_older_app().await?;
    alice.quits_app().await?;
    alice.layout_copy_can_be_written(true).await?;
    alice.opens_app().await?;
    // Its copy has no tab for the terminal she opened since: it gives it one.
    let (windows, tabs) = (ahead.len(), ahead.values().map(|tabs| tabs.len()).sum::<usize>());
    alice
        .sees_that("sees her windows, and every terminal in a tab", move |s| {
            let count = |of: &serde_json::Value| of.as_array().map_or(0, Vec::len);
            count(&s["windows"]) == windows && count(&s["tabs"]) == tabs
        })
        .await?;
    let shown = alice.windows().await?;
    let there = opens_a_tab(&alice).await?;

    alice.installs_this_app().await?;
    reopens(&alice).await?;
    let mut both = ahead;
    for (window, tabs) in there {
        let new = tabs.into_iter().filter(|(tab, _)| !shown[&window].contains_key(tab));
        both.entry(window.clone()).or_default().extend(new);
    }
    alice.sees_windows(&both).await?;
    let guessed = "An older Yori was used with windows saved at ";
    alice.sees_that("sees what was put back", |s| said(s, guessed)).await?;
    Ok(())
}

/// Whether the footer starts so.
fn said(state: &serde_json::Value, words: &str) -> bool {
    state["footer"].as_str().is_some_and(|footer| footer.starts_with(words))
}
