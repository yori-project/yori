//! A workspace and its layout across devices: the same workspace on a second
//! device, and the two homes a layout can have.

use crate::prelude::*;

/// S-052: the same workspace on a second device: pins, and a shared session's tabs and splits, follow; concurrent splits both kept.
#[scenario(id = "S-052", tags = ["app", "network"])]
async fn the_same_workspace_on_a_second_device(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let desktop = w.machine("desktop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    w.pairs(&desktop, &studio).await?;
    // Before anyone's app attaches, studio's shell prints far more than a
    // screen: its first lines have scrolled off.
    let bob = w.person("bob").owner_on(&studio).await?;
    // The folders she pins there.
    let made = bob.runs(&studio, &["/bin/sh", "-c", "mkdir -p src docs"]).await?;
    bob.sees_it_exit_with(&made, 0).await?;
    let t = bob.start(&studio, "work", Program::Shell).await?;
    bob.attach(&t).await?;
    bob.types(&t, "i=1; while [ $i -le 200 ]; do echo history-$i; i=$((i+1)); done; echo printed-$((100+100))\r")
        .await?;
    bob.sees(&t, "printed-200").await?;
    // Kai joins the session, so it is shared: its tabs and splits are
    // studio's, the same on each of her devices.
    let invite = bob.invites(&t, Role::Viewer).await?;
    let _kai = w.person("kai").on(&kai_box).joins_with(&invite, &t).await?;

    // On her laptop: two tabs and three splits of the session, two pins.
    // Their windows have room for the story's splits: each split halves
    // the pane it splits, which 960 × 640 has no room for.
    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    // Studio's sessions are listed once it answers.
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    let right = alice.splits(&t).await?;
    alice.splits(&right).await?;
    alice.does("tab.new", &[]).await?;
    alice.pins(&studio, "src").await?;
    alice.pins(&studio, "docs").await?;

    // On her desktop the same tabs, splits and pins appear, and each pane
    // scrolls back to what was printed before it attached.
    let there = w.person("alice").on(&desktop).sized(1280, 900).app().await?;
    there.opens_app().await?;
    // Its first launch opens a tab of its own (the desktop's home); the
    // session's tabs come from studio once it answers, and its row goes
    // to them.
    there.sees_machine(&studio, MachineState::Direct).await?;
    there
        .sees_that("sees work's two tabs", |s| {
            s["tabs"].as_array().is_some_and(|t| {
                t.iter().filter(|t| t["group"]["label"].as_str().is_some_and(|l| l.starts_with("work"))).count() == 2
            })
        })
        .await?;
    there.opens_session(&t).await?;
    there.sees_panes(3).await?;
    there
        .sees_that("sees two pins on studio", |s| {
            s["sidebar"]["pins"]
                .as_array()
                .is_some_and(|p| p.iter().filter(|p| p["folder"] == "src" || p["folder"] == "docs").count() == 2)
        })
        .await?;
    // Its history has come before the wheel turns: far more rows than the
    // screen's (the wheel over a pane still without it scrolls nothing).
    there.sees(&t, "printed-200").await?;
    there
        .sees_that("has history in a pane", |s| {
            s["panes"].as_array().is_some_and(|p| p.iter().any(|p| p["scroll"]["total"].as_u64() > Some(150)))
        })
        .await?;
    there.scrolls_back(&t, 250).await?;
    there.sees_scrolled_back(&t, "history-2").await?;

    // She splits there: the laptop, back on the session's first tab,
    // shows the new pane within a second (story 3: told as
    // it happens, never at a later refresh), with a loaded machine's
    // headroom (`promised`).
    alice.opens_session(&t).await?;
    alice.sees_panes(3).await?;
    there.splits(&t).await?;
    alice.sees_panes(4).within_promise(Duration::from_secs(1), "another device's split, told as it happens").await?;
    // Both split at the same moment: both splits are kept (down, where
    // the window has room for two more).
    let (a, b) = tokio::join!(alice.splits_down(&right), there.splits_down(&right));
    a?;
    b?;
    alice.sees_panes(6).await?;
    there.sees_panes(6).await?;
    Ok(())
}

/// S-103: two homes for a layout: each device's own while solo, the machine's once shared, each device's copy after.
// Alice's session
// `api` on studio, which her laptop and her desktop are paired with. While
// nobody else is a member it is solo: each of her apps keeps its own tabs
// and splits, studio keeps none, and a terminal new to it (another
// device's split, one started at the command line) gets a new tab at the
// end of its group on the device that hasn't placed it. Kai joins it as an
// editor at his command line, so studio says it is shared: the laptop, the first of her
// devices studio hears from (the desktop's app is closed then), sends its
// layout, which becomes the session's structure; Kai's app and the desktop,
// opened again, show it, and a split made on the laptop shows for all
// three. Kai leaves: studio keeps no tabs of it again, each of her devices
// keeps the shared layout as its own, and a split on the desktop stays
// the desktop's.
#[scenario(id = "S-103", tags = ["app", "cli", "network"])]
async fn two_homes_for_a_layout(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let desktop = w.machine("desktop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    w.pairs(&desktop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api1 = at_laptop.start(&studio, "api", Program::Shell).await?;

    // Room for the story's splits.
    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    let there = w.person("alice").on(&desktop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    there.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    there.sees_machine(&studio, MachineState::Direct).await?;

    // Solo: the laptop splits api; the desktop, with no layout of its own
    // for it, opens it side by side and splits its first pane down. Each
    // keeps its own, and studio keeps none.
    alice.opens_session(&api1).await?;
    alice.splits(&api1).await?;
    alice.sees_tabs("api · studio", "[api/1, api/2]").await?;
    there.opens_session(&api1).await?;
    there.sees_tabs("api · studio", "[api/1, api/2]").await?;
    there.splits_down(&api1).await?;
    there.sees_tabs("api · studio", "[api/1, api/3, api/2]").await?;
    // The desktop's split is a terminal new to the laptop: a tab of its
    // own at the end of api's group.
    alice.sees_tabs("api · studio", "[api/1, api/2] [api/3]").await?;
    // So is one started at the command line, on both.
    let api4 = at_laptop.starts_another(&api1, Program::Shell).await?;
    alice.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4]").await?;
    there.sees_tabs("api · studio", "[api/1, api/3, api/2] [api/4]").await?;
    at_laptop.sees_layout(&api1, "no tabs").await?;

    // Shared: the desktop's app is closed; Kai joins api as an editor, and
    // the laptop's layout becomes api's structure.
    there.quits_app().await?;
    let invite = at_laptop.invites(&api1, Role::Editor).await?;
    let _kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &api1).await?;
    at_laptop.sees_layout(&api1, "[api/1 | api/2] [api/3] [api/4]").await?;
    let kai = w.person("kai").on(&kai_box).sized(1280, 900).app().await?;
    kai.opens_app().await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    kai.opens_session(&api1).await?;
    kai.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4]").await?;
    // The desktop, opened again, adopts it.
    there.opens_app().await?;
    there.sees_machine(&studio, MachineState::Direct).await?;
    there.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4]").await?;
    // A split on the laptop shows for everyone.
    alice.goes_to_the_pane_of(&api4).await?;
    let api5 = alice.splits(&api4).await?;
    at_laptop.sees_layout(&api1, "[api/1 | api/2] [api/3] [api/4 | api/5]").await?;
    kai.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4, api/5]").await?;
    there.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4, api/5]").await?;

    // Solo again: Kai leaves. Studio keeps no tabs of api, each of
    // Alice's devices keeps the shared layout as its own (nothing moves),
    // and a split on the desktop is the desktop's alone.
    kai.leaves_shared(&api1).await?;
    at_laptop.sees_layout(&api1, "no tabs").await?;
    alice.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4, api/5]").await?;
    there.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4, api/5]").await?;
    there.goes_to_the_pane_of(&api5).await?;
    there.splits_down(&api5).await?;
    there.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4, api/5, api/6]").await?;
    alice.sees_tabs("api · studio", "[api/1, api/2] [api/3] [api/4, api/5] [api/6]").await?;
    at_laptop.sees_layout(&api1, "no tabs").await?;
    Ok(())
}
