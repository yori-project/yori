//! The session history.

use crate::prelude::*;

/// S-066: the session history.
// S-061's sharing, then S-062's, S-064's and
// S-065's steps in one run; Alice opens `api · history` from the Share
// dialog's footer: the invite made and used, each control change and role
// change in order, each with its time and its people's colours. `yori
// history api --on studio --json` at the laptop says the same (the export);
// after studio's daemon restarts it is all still there. Kai's app has
// no way to it and studio refuses his request, as for a session he may not
// see: only studio's owners read its history.
#[scenario(id = "S-066", tags = ["app", "cli", "network"])]
async fn the_session_history(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api = at_laptop.start(&studio, "api", Program::Default).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api).await?;
    alice.drives(&api).await?;

    // S-061: she shares api from her app, and Kai joins with the line.
    alice.opens_share(&api).await?;
    alice.sees_the_share_dialog("api").await?;
    alice.clicks("Watch and drive when handed control").await?;
    alice.clicks("Make key code").await?;
    alice.sees_a_key_code().await?;
    alice.clicks("Copy").await?;
    let line = alice.sees_it_copied().await?;
    let kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with_the_line(&line, &studio, &alice, &api).await?;
    kai_at_cli.is_watching(&api).await?;
    kai_at_cli.detach(&api).await?;
    alice.clicks("Close").await?;
    let kai = w.person("kai").on(&kai_box).app().await?;
    kai.opens_app().await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    kai.opens_session(&api).await?;
    kai.is_watching(&api).await?;

    // S-062: he asks, she hands over with ⌘Y, he hands back.
    kai.clicks_on_the_pane(&api, "Ask to drive").await?;
    kai.asks_in_the_pane(&api).await?;
    alice.sees_the_card(&api, "kai").await?;
    alice.presses("cmd-y").await?;
    kai.drives(&api).await?;
    kai.hands_back(&api).await?;
    alice.drives(&api).await?;
    // S-064: she hands it over from Jump anywhere, and takes it back.
    alice.does("drive.hand-over", &["kai"]).await?;
    kai.drives(&api).await?;
    alice.presses("cmd-j").await?;
    alice.drives(&api).await?;
    // S-065: he drives again; she makes him a viewer, and revokes an
    // unused key code.
    alice.does("drive.hand-over", &["kai"]).await?;
    kai.drives(&api).await?;
    alice.goes_to_the_pane_of(&api).await?;
    alice.presses("cmd-s").await?;
    alice.sees_the_share_dialog("api").await?;
    alice.sees_with_access("kai", "editor", "driving api").await?;
    alice.scrolls_to("Role of kai: Watch only").await?;
    alice.clicks("Role of kai: Watch only").await?;
    kai.is_watching(&api).await?;
    alice.sees_with_access("kai", "viewer", "here").await?;
    alice.clicks("Make key code").await?;
    alice.sees_a_key_code().await?;
    alice.scrolls_to("Revoke key code").await?;
    alice.clicks("Revoke key code").await?;
    alice.sees_that("sees the unused key code gone", |s| s["share"]["code"].is_null()).await?;

    // While he is still a member: his app has no way to the history, and
    // studio refuses his request as for a session he may not see (only
    // studio's owners read its history).
    kai.is_refused_doing("session.history", &[], "only an owner of studio reads its sessions' history").await?;
    kai.sees_that("has no history open", |s| s["history"].is_null()).within(Duration::ZERO).await?;
    kai_at_cli.is_refused_the_history(&studio, &api, "no session called \"api\"").await?;

    // She removes him (S-065's last step).
    alice.scrolls_to("Remove kai").await?;
    alice.clicks("Remove kai").await?;
    alice.scrolls_to("Remove kai from api").await?;
    alice.clicks("Remove kai from api").await?;
    kai.sees_note(&api, "removed").await?;
    alice.sees_no_access_for("kai").await?;

    // She opens the history from the dialog's footer: all of it, in order,
    // with times and colours (studio calls her key "laptop").
    alice.scrolls_to("Open the session's history").await?;
    alice.clicks("Open the session's history").await?;
    let happened = [
        "laptop made a key code (watch and drive when handed control",
        "kai joined with a key code, as an editor",
        "laptop handed api/1 to kai",
        "kai handed api/1 back to laptop",
        "laptop handed api/1 to kai",
        "laptop took control of api/1 from kai",
        "laptop handed api/1 to kai",
        "laptop made kai a viewer",
        "kai stopped driving api/1: laptop made them a viewer",
        "laptop made a key code (watch only",
        "laptop revoked an unused key code",
        "laptop removed kai",
    ];
    let shown = alice.sees_the_history("api", &happened).await?;
    // His key code and his coming in are one line.
    let joins = shown.iter().filter(|e| e["text"].as_str().is_some_and(|t| t.starts_with("kai joined"))).count();
    anyhow::ensure!(joins == 1, "kai's join is one line: {shown:#?}");

    // The export says the same, entry for entry, as far as the tab showed.
    let alice_at_cli = w.person("alicecli").cli().owner_on(&laptop).await?;
    let same = |shown: &[serde_json::Value], exported: &[serde_json::Value]| -> Result<()> {
        let newest = shown.first().and_then(|e| e["number"].as_u64()).unwrap_or(0);
        let tab: Vec<(u64, String)> = shown
            .iter()
            .rev()
            .map(|e| (e["number"].as_u64().unwrap_or(0), e["text"].as_str().unwrap_or("").to_string()))
            .collect();
        let cli: Vec<(u64, String)> = exported
            .iter()
            .map(|e| (e["number"].as_u64().unwrap_or(0), e["text"].as_str().unwrap_or("").to_string()))
            .filter(|(n, _)| *n <= newest)
            .collect();
        anyhow::ensure!(tab == cli, "the tab showed {tab:#?}\nthe export said {cli:#?}");
        Ok(())
    };
    let exported = alice_at_cli.reads_the_history(&studio, &api).await?;
    same(&shown, &exported)?;

    // Studio's daemon restarts: it is all still there, in the tab (read
    // again as her app reconnects) and in the export.
    studio.restarts_onto_a_new_build().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    let again = alice.sees_the_history("api", &happened).await?;
    // As the tab shows them, newest first: the oldest of `again` as many.
    let kept: Vec<serde_json::Value> = again.iter().rev().take(shown.len()).cloned().collect();
    same(&shown, &kept)?;
    let exported = alice_at_cli.reads_the_history(&studio, &api).await?;
    same(&shown, &exported)?;
    Ok(())
}
