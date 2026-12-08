//! An owner takes a pane of a shared session private in the app, with the
//! reading of the pane bars, the strip and the sidebar it checks.

use crate::prelude::*;

/// S-105: an owner takes a pane of a shared session private in the app; the others' panes just close.
// Alice's
// `api` on studio: three terminals split in one tab and a fourth in a tab
// of its own, in her laptop's app; Kai joins it as an editor, so it is
// shared and its layout is studio's, the same in his app. Kai's pane
// doesn't lift (the bar's words), and his "Move pane to a private session"
// is refused by studio. A tab's only pane never goes private: Alice's app
// doesn't ask, and studio refuses a client that does. Alice, its Owner,
// drags the pane of `api/2` by its bar onto the strip: its terminal goes
// on in `api-2`, a session of her own, a tab of that same pane in her
// window; Kai's pane on it just closes with the shared layout, nothing
// saying why or who, and his app never lists `api-2`. She moves `api/3`
// by the command; `api/1`, left alone in its tab, stays.
#[scenario(id = "S-105", tags = ["app", "cli", "network"])]
async fn an_owner_takes_a_pane_of_a_shared_session_private_in_the_app(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api1 = at_laptop.start(&studio, "api", Program::Shell).await?;

    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api1).await?;
    let api2 = alice.splits(&api1).await?;
    let api3 = alice.splits(&api2).await?;
    let api4 = alice.splits_down(&api3).await?;
    alice.goes_to_the_pane_of(&api4).await?;
    alice.does("pane.to-tab", &[]).await?;
    alice.sees_tabs("api · studio", "[api/1, api/2, api/3] [api/4]").await?;
    // Solo, a pane is hers to move to a tab; there is nothing to take private.
    alice
        .sees_that("sees api/2's bar not offer a private session", |s| private_of(s, "api", "2") == Some(false))
        .await?;

    // Shared: Kai joins as an editor, and her layout is api's.
    let invite = at_laptop.invites(&api1, Role::Editor).await?;
    let _kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &api1).await?;
    at_laptop.sees_layout(&api1, "[api/1 | (api/2 | api/3)] [api/4]").await?;
    let kai = w.person("kai").on(&kai_box).sized(1280, 900).app().await?;
    kai.opens_app().await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    kai.opens_session(&api1).await?;
    kai.sees_tabs("api · studio", "[api/1, api/2, api/3] [api/4]").await?;

    // Only its Owner: Kai's pane doesn't lift, and studio refuses his ask.
    kai.goes_to_the_pane_of(&api2).await?;
    kai.drags_the_pane_but_it_stays(&api2, "api is shared: its panes stay in their tabs").await?;
    kai.does("pane.to-private", &[]).await?;
    kai.sees_the_pane_say(&api2, "only an owner of api can move api/2 to a private session").await?;
    kai.sees_tabs("api · studio", "[api/1, api/2, api/3] [api/4]").await?;

    // A tab's only pane never goes private: her
    // app doesn't ask, and studio refuses a client that does.
    alice
        .sees_that("sees api/2's bar offer a private session, and api/4's not", |s| {
            private_of(s, "api", "2") == Some(true) && private_of(s, "api", "4") == Some(false)
        })
        .await?;
    alice.goes_to_the_pane_of(&api4).await?;
    alice.is_refused_doing("pane.to-private", &[], "it's its tab's only pane").await?;
    at_laptop.tries_to_move_to_a_private_session(&api4).await?;
    at_laptop.is_refused("api/4 is its tab's only pane: it can't leave api").await?;

    // Alice drags api/2 out by its bar: the same pane, in a session of her own.
    alice.goes_to_the_pane_of(&api2).await?;
    alice.types(&api2, "echo before-$((40+2))\r").await?;
    kai.sees(&api2, "before-42").await?;
    let private2 = alice.drags_to_a_private_session(&api2).await?;
    alice.sees_tabs("api · studio", "[api/1, api/3] [api/4]").await?;
    alice.sees_tabs("api-2 · studio", "[api-2/2]").await?;
    alice.sees_session_listed(&private2).await?;
    at_laptop.sees_layout(&api1, "[api/1 | api/3] [api/4]").await?;
    // Kai's pane on it just closed with the shared layout: nothing says
    // why or who, and he never lists api-2.
    kai.sees_tabs("api · studio", "[api/1, api/3] [api/4]").await?;
    kai.sees_no_app_pane_of(&api2).await?;
    kai.sees_that("sees nothing said of it", nothing_said).await?;
    kai.sees_that("sees no api-2 listed", |s| !lists_session(s, "api-2")).await?;
    // It runs on, hers alone, what it showed still there. The move ended
    // control, so nobody drives it: she takes it, and once she drives, it
    // takes her pane's size (in a tab of its own, wider), and she types.
    // Typed first, her first key would take it and resize it at once, and
    // the shell's redraw of its line for the new width can wipe a line's
    // output from the screen, in any terminal.
    alice.sees(&private2, "before-42").await?;
    alice.takes(&private2).await?;
    alice.drives(&private2).await?;
    alice.sees_that("sees api-2/2 take the size of its own tab", |s| took_its_pane_size(s, "api-2", "2")).await?;
    alice.types(&private2, "echo after-$((50+5))\r").await?;
    alice.sees(&private2, "after-55").await?;

    // By the command: api/3 goes to api-3.
    alice.goes_to_the_pane_of(&api3).await?;
    alice.moves_the_pane_to_a_private_session(&api3).await?;
    alice.sees_tabs("api · studio", "[api/1] [api/4]").await?;
    alice.sees_tabs("api-3 · studio", "[api-3/3]").await?;
    // Each group where it was asked from: api-2 let go at the strip's end,
    // api-3 right after the group it left.
    alice
        .sees_that("sees studio's groups in the order api, api-3, api-2", |s| {
            studio_groups(s) == ["api · studio", "api-3 · studio", "api-2 · studio"]
        })
        .await?;
    kai.sees_tabs("api · studio", "[api/1] [api/4]").await?;
    kai.sees_that("sees nothing said of it", nothing_said).await?;

    // api/1 is its tab's only pane now: it stays.
    alice.goes_to_the_pane_of(&api1).await?;
    alice.is_refused_doing("pane.to-private", &[], "it's its tab's only pane").await?;
    alice.sees_tabs("api · studio", "[api/1] [api/4]").await?;
    Ok(())
}

/// Whether the bar of the pane showing `session`/`name` takes it to a
/// private session when dragged onto a strip (`panes[].bar.private`).
fn private_of(s: &serde_json::Value, session: &str, name: &str) -> Option<bool> {
    let p = s["panes"].as_array()?.iter().find(|p| p["session_name"] == session && p["name"] == name)?;
    p["bar"]["private"].as_bool()
}

/// The terminal shown as `session`/`name` is its pane's size: its driver's
/// size has reached its daemon and come back (`panes[].size`, the
/// terminal's, against `panes[].cells`, the pane's).
fn took_its_pane_size(s: &serde_json::Value, session: &str, name: &str) -> bool {
    let pane = s["panes"].as_array().and_then(|a| a.iter().find(|p| p["session_name"] == session && p["name"] == name));
    pane.is_some_and(|p| p["size"] == p["cells"])
}

/// No pane's bar and no footer says anything now (`panes[].refused`, `message`).
fn nothing_said(s: &serde_json::Value) -> bool {
    s["message"].is_null() && s["panes"].as_array().is_some_and(|a| a.iter().all(|p| p["refused"].is_null()))
}

/// The labels of studio's groups on the strip, in order.
fn studio_groups(s: &serde_json::Value) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for t in s["tabs"].as_array().map(|a| a.iter()).into_iter().flatten() {
        if let Some(label) = t["group"]["label"].as_str().filter(|l| l.ends_with("· studio"))
            && labels.last().map(String::as_str) != Some(label)
        {
            labels.push(label.to_string());
        }
    }
    labels
}

/// Whether the sidebar lists a session called `name`.
fn lists_session(s: &serde_json::Value, name: &str) -> bool {
    ["sessions", "shared"]
        .iter()
        .any(|k| s["sidebar"][k].as_array().is_some_and(|a| a.iter().any(|r| r["name"] == name)))
}
