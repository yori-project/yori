//! The order is measured from the window's actual clickable rectangles.
use super::layouts::{in_one_window, pick};
use crate::prelude::*;

const THREE: &str = r#"{"format":1,"root":{"type":"column","head":["collapse","spacer","window-buttons"],"children":[
    {"type":"tabs","pieces":["jump","spacer","new-tab"]},
    {"type":"panes","bar":["close","split","browser"]},
    {"type":"account","pieces":["settings","spacer","add-machine"]}
]}}"#;

/// S-247: a reordered pane bar and controls in the other bars.
#[scenario(id = "S-247", tags = ["app"])]
async fn inside_the_blocks(w: &mut World) -> Result<()> {
    let alice = in_one_window(w).await?;
    alice.sees_panes(1).await?;
    check_order(&alice).await?;
    check_empty_bar(&alice).await?;
    check_priority(&alice).await?;
    check_buttons(&alice).await
}

async fn check_order(alice: &Person) -> Result<()> {
    alice.saves_layout("three", THREE).await?;
    pick(alice, "three").await?;
    alice.presses("escape").await?;
    alice.sees_buttons_in_a_row(&["Close pane", "Split", "Split browser"]).await?;
    alice.sees_no_button_like("Invite people").await?;
    alice.sees_buttons_in_a_row(&["Settings", "Add a machine"]).await?;
    alice.sees_buttons_in_a_row(&["Jump anywhere", "New tab"]).await
}

async fn check_empty_bar(alice: &Person) -> Result<()> {
    let rows = alice.terminal_rows().await?;
    let empty = THREE.replace(r#"["close","split","browser"]"#, "[]");
    alice.saves_layout("empty-bar", &empty).await?;
    pick(alice, "empty-bar").await?;
    alice.sees_no_button_like("Close pane").await?;
    anyhow::ensure!(alice.terminal_rows().await? > rows, "no extra terminal rows");
    Ok(())
}

async fn check_priority(alice: &Person) -> Result<()> {
    let narrow = r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes","min":0,"size":84,"bar":["split","browser","close"],"drop-order":["browser","split"]},
        {"type":"empty"}]}}"#;
    alice.saves_layout("narrow", narrow).await?;
    pick(alice, "narrow").await?;
    alice.sees_no_button_like("Split browser").await?;
    alice.sees_buttons_in_a_row(&["Split", "Close pane"]).await
}

async fn check_buttons(alice: &Person) -> Result<()> {
    pick(alice, "three").await?;
    let original = alice.current_window().await?;
    alice.does("window.new", &[]).await?;
    anyhow::ensure!(alice.current_window().await? != original, "no second window");
    alice.sees_that("a terminal is running in the new window", |s| s["panes"][1]["state"] == "running").await?;
    use_window_buttons(alice).await?;
    alice.sees_that("sees the first window again", move |s| s["window"]["id"] == original).await
}

async fn use_window_buttons(alice: &Person) -> Result<()> {
    alice
        .sees_buttons_in_a_row(&[
            "Collapse or expand the sidebar",
            "Close window",
            "Minimize window",
            "Maximize or restore window",
        ])
        .await?;
    alice.clicks("Maximize or restore window").await?;
    alice.clicks("Minimize window").await?;
    alice.clicks("Close window").await?;
    alice.sees_that("is asked before ending the terminal", |s| s["prompt"]["confirm"] == "Close window").await?;
    alice.presses("enter").await
}
