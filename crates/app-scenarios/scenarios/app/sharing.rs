//! People in a shared session: who is here and where they look, and
//! a server's session shared from the laptop.

use crate::prelude::*;

/// S-060: who is here, and where they look.
// Alice on her laptop with her session `api` on
// studio (two terminals), Kai on kai-box, an editor of `api` from the
// first step (a protocol invite, joined at his command line).
// Each app draws the other in the same colour and initial; where
// Kai's focused pane is, Alice's bars follow within a second; a tab of
// another session of his own makes him away there, and nothing of that
// session reaches studio's members; his `yori attach` window is still one
// avatar.
#[scenario(id = "S-060", tags = ["app", "cli", "network"])]
async fn who_is_here_and_where_they_look(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    // Alice's session on studio, started from her laptop (its key: hers).
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api1 = at_laptop.start(&studio, "api", Program::Shell).await?;
    // Kai joins as an editor at his command line on kai-box, then closes
    // the window it opened on api's terminal.
    let invite = at_laptop.invites(&api1, Role::Editor).await?;
    let kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &api1).await?;
    kai_at_cli.drives(&api1).await?;
    kai_at_cli.detach(&api1).await?;
    let api2 = at_laptop.starts_another(&api1, Program::Shell).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    let kai = w.person("kai").on(&kai_box).app().await?;
    alice.opens_app().await?;
    kai.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api1).await?;
    kai.opens_session(&api1).await?;
    kai.goes_to_the_pane_of(&api1).await?;

    // Each draws the other in the same colour and initial, and draws
    // themselves last: Alice is her laptop's key, which studio
    // calls "laptop".
    let kai_to_alice = alice.sees_avatar(&api1, "kai", Some(true)).await?;
    let alice_herself = alice.sees_themselves(&api1).await?;
    let alice_to_kai = kai.sees_avatar(&api1, "laptop", None).await?;
    let kai_himself = kai.sees_themselves(&api1).await?;
    anyhow::ensure!(kai_to_alice["initial"] == "K" && kai_himself["initial"] == "K", "{kai_to_alice} {kai_himself}");
    anyhow::ensure!(
        alice_to_kai["initial"] == "L" && alice_herself["initial"] == "L",
        "{alice_to_kai} {alice_herself}"
    );
    anyhow::ensure!(kai_to_alice["colour"] == kai_himself["colour"], "kai: {kai_to_alice} and {kai_himself}");
    anyhow::ensure!(alice_to_kai["colour"] == alice_herself["colour"], "alice: {alice_to_kai} and {alice_herself}");
    anyhow::ensure!(kai_to_alice["colour"] != alice_herself["colour"], "two people in one session, one colour");
    anyhow::ensure!(kai_to_alice["you"] == false && alice_herself["you"] == true);
    // The role only in words.
    anyhow::ensure!(
        kai_to_alice["tooltip"].as_str().is_some_and(|t| t.starts_with("kai · editor · ")),
        "{kai_to_alice}"
    );

    // Kai focuses api/2: within a second Alice's api/2 bar shows him at
    // full strength and her api/1 bar dimmed, with a loaded
    // machine's headroom (`promised`).
    kai.goes_to_the_pane_of(&api2).await?;
    let second = Duration::from_secs(1);
    alice.sees_avatar(&api2, "kai", Some(true)).within_promise(second, "where he looks, followed").await?;
    alice.sees_avatar(&api1, "kai", Some(false)).within_promise(second, "where he looks, followed").await?;

    // A tab of another session of his own, on kai-box: away from both, and
    // nothing of that session, nor of kai-box, reaches Alice.
    kai.does("session.new", &[]).await?;
    alice.sees_avatar(&api2, "kai", Some(false)).await?;
    alice.sees_avatar(&api1, "kai", Some(false)).await?;
    alice.sees_no_machine("kai-box").await?;
    alice
        .sees_that("sees nobody but kai and herself on her bars", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter()
                    .flat_map(|p| p["bar"]["members"].as_array().into_iter().flatten())
                    .all(|m| m["name"] == "kai" || m["you"] == true)
            })
        })
        .await?;

    // His second client, a `yori attach` window on api/1: still one
    // avatar, looking at it while it is attached.
    kai_at_cli.attach(&api1.numbered()).await?;
    alice.sees_avatar(&api1, "kai", Some(true)).await?;
    alice.sees_avatar(&api2, "kai", Some(false)).await?;
    Ok(())
}

/// S-061: sharing a server's session from the laptop.
// Alice's session `api` runs on her
// server studio; her app on the laptop opens Share from the pane bar's
// invite button (nothing is made until she asks), picks "Watch and
// drive when handed control", makes a key code and copies the line the
// joiner runs, `yori join <code> --at <studio's address as the laptop
// dials it>`. Kai runs it at his command line on kai-box (at
// his own address of studio, as the dialog's "or another address" says),
// her app asks her to compare the six digits and she lets him in.
// Kai's app lists `api` under "Shared with you", and her People with
// access lists him as an editor, here. The code is in no log and
// none of her app's files.
#[scenario(id = "S-061", tags = ["app", "cli", "network"])]
async fn sharing_a_servers_session_from_the_laptop(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    let studio_at = w.net().between(&laptop, &studio)?.address_of(&studio)?.to_string();
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    // Her login shell, whose short title leaves its bar room for every button.
    let api = at_laptop.start(&studio, "api", Program::Default).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&api).await?;

    // Share, from the pane bar: watch only and 10 minutes chosen, and no
    // key code until she asks for one.
    alice.opens_share(&api).await?;
    let dialog = alice.sees_the_share_dialog("api").await?;
    anyhow::ensure!(
        dialog["code"].is_null() && dialog["they_can"] == "viewer" && dialog["works_for"] == 600,
        "the dialog opens with nothing made, watch only, 10 minutes: {dialog}"
    );
    anyhow::ensure!(dialog["machine_name"] == "studio", "the dialog is for studio's session: {dialog}");
    alice.clicks("Watch and drive when handed control").await?;
    alice.clicks("Make key code").await?;
    let line = alice.sees_a_key_code().await?;
    alice.clicks("Copy").await?;
    let copied = alice.sees_it_copied().await?;
    anyhow::ensure!(copied == line, "copied {copied:?}, shown {line:?}");
    let at = format!(" --at {studio_at}");
    anyhow::ensure!(copied.ends_with(&at), "the line names studio as the laptop dials it ({studio_at}): {copied:?}");
    let code = copied.split_whitespace().nth(2).unwrap_or_default().to_string();

    // Kai runs it at his command line; her app asks her, and she lets him in.
    let kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with_the_line(&copied, &studio, &alice, &api).await?;
    alice
        .sees_that("is told kai joined api", |s| s["share"]["said"].as_str().is_some_and(|t| t == "kai joined api"))
        .await?;
    kai_at_cli.is_watching(&api).await?;

    // His app lists api under "Shared with you"; her list has him, an
    // editor, here.
    let kai = w.person("kai").on(&kai_box).app().await?;
    kai.opens_app().await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    kai.sees_that("sees api under Shared with you", |s| {
        s["sidebar"]["shared"].as_array().is_some_and(|a| a.iter().any(|r| r["name"] == "api"))
    })
    .await?;
    alice.sees_with_access("kai", "editor", "here").await?;

    // The code is in no daemon's log, nor in either app's files.
    alice.keeps_no_key_code(&code, &[&laptop, &studio, &kai_box])?;
    kai.keeps_no_key_code(&code, &[])?;
    Ok(())
}
