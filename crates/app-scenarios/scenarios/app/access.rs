//! Who has access: roles changed and people removed, and the app
//! told when access changes.

use super::control::kai_edits_api;
use crate::prelude::*;

/// S-065: roles changed, people removed.
// As S-062's people, Kai an editor of
// `api` on studio. He drives; Alice opens Share (⌘S) and sets him to
// "Watch only": he stops driving at once, told so, and his ⌘J says
// "viewers can't drive". She makes a key code and revokes it from her
// list, unused. She removes Kai, asked first in his row: his panes are
// detached saying why (as S-054), and her list no longer has him.
#[scenario(id = "S-065", tags = ["app", "network"])]
async fn roles_changed_people_removed(w: &mut World) -> Result<()> {
    let (_studio, api, alice, kai) = kai_edits_api(w).await?;
    alice.does("drive.hand-over", &["kai"]).await?;
    kai.drives(&api).await?;

    // Watch only: he stops driving at once, and is told.
    alice.goes_to_the_pane_of(&api).await?;
    alice.presses("cmd-s").await?;
    alice.sees_the_share_dialog("api").await?;
    alice.sees_with_access("kai", "editor", "driving api").await?;
    alice.scrolls_to("Role of kai: Watch only").await?;
    alice.clicks("Role of kai: Watch only").await?;
    kai.is_watching(&api).await?;
    // She is in the session: named as her presence names her.
    kai.sees_announced(&api, "laptop made you a viewer").await?;
    alice.sees_with_access("kai", "viewer", "here").await?;
    kai.presses("cmd-j").await?;
    kai.sees_message("viewers can't drive").await?;
    kai.is_watching(&api).within(Duration::ZERO).await?;

    // An unused key code, revoked from the list.
    alice.clicks("Make key code").await?;
    alice.sees_a_key_code().await?;
    alice
        .sees_that("sees the unused key code in her list", |s| {
            s["share"]["people"].as_array().is_some_and(|p| p.iter().any(|p| p["kind"] == "invite"))
        })
        .await?;
    alice.scrolls_to("Revoke key code").await?;
    alice.clicks("Revoke key code").await?;
    alice
        .sees_that("sees it gone, from the list and the dialog", |s| {
            s["share"]["code"].is_null()
                && s["share"]["people"].as_array().is_some_and(|p| !p.iter().any(|p| p["kind"] == "invite"))
        })
        .await?;

    // Remove Kai: asked first, in his row, then he is cut off.
    alice.scrolls_to("Remove kai").await?;
    alice.clicks("Remove kai").await?;
    alice
        .sees_that("is asked first what removing kai ends", |s| {
            s["share"]["people"].as_array().is_some_and(|p| {
                p.iter().any(|p| {
                    p["name"] == "kai"
                        && p["removing"].as_str().is_some_and(|t| {
                            t.starts_with("Remove kai from api? They are disconnected from it now: watching api/1")
                        })
                })
            })
        })
        .await?;
    alice.scrolls_to("Remove kai from api").await?;
    alice.clicks("Remove kai from api").await?;
    kai.sees_note(&api, "removed").await?;
    alice.sees_no_access_for("kai").await?;
    Ok(())
}

/// S-069: who has access, told when it changes.
// Alice's Share
// dialog is open on `api`; Bob, at studio, invites someone and changes
// the role of Kai (an editor who isn't connected) there. Nothing happens
// in Alice's app meanwhile (no focus change, nobody comes or goes), yet
// her People with access shows both within 2 s: studio told its owners
// that who has access changed (`AccessChanged`). Kai's `yori machines`
// at kai-box says the role studio gives him now.
#[scenario(id = "S-069", tags = ["app", "cli", "network"])]
async fn who_has_access_told_when_it_changes(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let laptop = w.machine("laptop").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api = at_laptop.start(&studio, "api", Program::Shell).await?;
    let invite = at_laptop.invites(&api, Role::Editor).await?;
    let kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &api).await?;
    kai_at_cli.drives(&api).await?;
    kai_at_cli.detach(&api).await?;
    kai_at_cli.sees_machines_list(&studio, "editor in api").await?;
    let bob = w.person("bob").owner_on(&studio).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api).await?;
    alice.goes_to_the_pane_of(&api).await?;
    alice.presses("cmd-s").await?;
    alice.sees_the_share_dialog("api").await?;
    alice.sees_with_access("kai", "editor", "not here").await?;
    alice
        .sees_that("sees no unused key code in her list", |s| {
            s["share"]["people"].as_array().is_some_and(|p| !p.iter().any(|p| p["kind"] == "invite"))
        })
        .await?;

    // Bob invites someone at studio: within 2 s her list has the unused
    // key code (told, as nothing else happens in her app),
    // with a loaded machine's headroom (`promised`).
    let _bobs = bob.invites(&api, Role::Viewer).await?;
    let told = Duration::from_secs(2);
    alice
        .sees_that("sees bob's unused key code in her list", |s| {
            s["share"]["people"].as_array().is_some_and(|p| p.iter().any(|p| p["kind"] == "invite"))
        })
        .within_promise(told, "a change of who has access, told")
        .await?;
    // He makes Kai a viewer there: her list says so.
    bob.changes_the_role_of("kai", &api, Role::Viewer).await?;
    alice.sees_with_access("kai", "viewer", "not here").within_promise(told, "a changed role, told").await?;

    // Kai's own machine lists the role studio gives him now.
    kai_at_cli.sees_machines_list(&studio, "viewer in api").await?;
    Ok(())
}
