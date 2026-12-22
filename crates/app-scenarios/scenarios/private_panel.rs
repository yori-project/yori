//! One real release asset, delivered by a controlled GitHub response.

use crate::prelude::*;

/// S-090: a private panel installed from the official GitHub URL keeps a draft across machines and moves its card privately.
#[scenario(id = "S-090", tags = ["app", "cli", "network"])]
async fn a_private_panel_keeps_its_draft_across_machines(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let guest = w.machine("guest").await?;
    w.pairs(&laptop, &studio).await?;
    let owner = w.person("alice").cli().owner_on(&studio).await?;
    let shared = owner.start(&studio, "work", Program::Cat).await?;
    let invite = owner.invites(&shared, Role::Viewer).await?;
    let viewer = w.person("kai").cli().on(&guest).joins_with(&invite, &shared).await?;
    viewer.detach(&shared).await?;
    let kai = w.person("kai").on(&guest).app().await?;
    kai.opens_app().await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    kai.opens_session(&shared).await?;

    let local = w.person("lou").cli().owner_on(&laptop).await?;
    let here = local.start(&laptop, "here", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&here).await?;
    alice.goes_to_the_pane_of(&here).await?;
    alice.types(&here, "mkdir -p panel-orchard && cd panel-orchard\r").await?;
    alice
        .sees_that("the focused shell has entered the controlled project", |s| {
            s["panes"].as_array().is_some_and(|panes| {
                panes.iter().any(|pane| {
                    pane["focused"] == true && pane["folder"].as_str().is_some_and(|f| f.ends_with("/panel-orchard"))
                })
            })
        })
        .await?;
    alice.focuses_window(true).await?;
    extensions_section(&alice).await?;
    install_and_edit(&alice).await?;
    switch_with_draft(&alice, &kai, &shared).await?;
    cancel_and_recover(&alice, &kai, &shared).await?;
    check_transfers(&alice, &kai, &shared, &here).await
}

async fn extensions_section(alice: &Person) -> Result<()> {
    alice.does("settings.open", &[]).await?;
    alice.clicks("Settings: Extensions").await?;
    alice.sees_button("Discover").await?;
    shot(alice, "extensions").await?;
    alice.clicks("Search extensions").await?;
    alice.presses("x").await?;
    alice.sees_button("Clear search").await?;
    alice.clicks("Clear search").await?;
    alice.clicks("Settings: Machines").await?;
    alice
        .sees_that("the catalogue leaves with its section", |s| {
            s["settings"]["section"] == "machines" && !s.to_string().contains("Search extensions")
        })
        .await?;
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

async fn switch_with_draft(alice: &Person, kai: &Person, shared: &Terminal) -> Result<()> {
    alice.does("extensions.open", &[]).await?;
    alice.sees_button("Discover").await?;
    alice.presses("Escape").await?;
    alice
        .sees_that("browsing preserved the draft", |s| s["panel"]["components"][1]["value"] == "Sketch the garden")
        .await?;
    alice.clicks("Access").await?;
    alice.clicks("Share project name").await?;
    alice.sees_button("Confirm send").await?;
    alice.focuses_window(false).await?;
    alice.focuses_window(true).await?;
    alice.sees_that("blur cancels confirmation", |s| !s.to_string().contains("Confirm send")).await?;
    alice.clicks("Share project name").await?;
    alice.sees_button("Confirm send").await?;
    let pending = alice.remembers_button("Confirm send").await?;
    alice.opens_session(shared).await?;
    alice.goes_to_the_pane_of(shared).await?;
    alice
        .sees_that("switch cancels the pending transfer", |s| {
            !s.to_string().contains("Confirm send") && s["panel"]["turn"] == 1
        })
        .await?;
    alice.types(shared, "ready-42\r").await?;
    kai.sees(shared, "ready-42").await?;
    alice.clicks_previous_position(&pending).await?;
    alice.sees_that("ignores the stale click", |s| s["panel"]["turn"] == 1 && s["panel"]["access"] == true).await?;
    alice.clicks("Back").await?;
    alice
        .sees_that("sees the unsaved draft", |s| {
            s["panel"]["components"][1]["value"] == "Sketch the garden"
                && s["panel"]["components"][2]["value"] == "Moonlight\nLanterns"
        })
        .await?;
    compose_after_terminal_clear(alice).await?;
    alice.commits_text(" by moonlight").await?;
    alice.clicks("Move to Done").await?;
    alice.sees_button("Done · Sketch the garden by moonlight").await?;
    second_note(alice).await?;
    kai.sees_that("sees only the shared terminal during editing", private).await?;
    shot(kai, "viewer").await?;
    alice.clicks("Move to Ideas").await?;
    alice.sees_button("Ideas · Sketch the garden by moonlight").await?;
    Ok(())
}

async fn compose_after_terminal_clear(alice: &Person) -> Result<()> {
    alice.clicks("Hide").await?;
    alice.composes("terminal").await?;
    alice
        .sees_that("sees the composition in the terminal", |s| {
            s["panes"]
                .as_array()
                .is_some_and(|panes| panes.iter().any(|p| p["focused"] == true && p["marked_text"] == "terminal"))
        })
        .await?;
    alice.does("panel.open", &[]).await?;
    alice.clicks("Title").await?;
    alice.composes("").await?;
    alice.composes("に").await?;
    alice.commits_text("に").await?;
    alice
        .sees_that("sees a new composition reach only the title", |s| {
            s["panel"]["components"][1]["value"] == "Sketch the gardenに"
        })
        .await?;
    alice.presses("Backspace").await?;
    Ok(())
}

async fn cancel_and_recover(alice: &Person, kai: &Person, shared: &Terminal) -> Result<()> {
    alice.composes("privatebud").await?;
    alice.clicks("Hide").await?;
    alice.composes("").await?;
    alice.commits_text("privatebud").await?;
    alice.commits_text("latebud").await?;
    alice
        .sees_that("unattributed input stays local with a recovery instruction", |s| {
            s["message"] == "Input not sent. Start and confirm a new composition." && !s.to_string().contains("latebud")
        })
        .await?;
    shot(alice, "input-blocked").await?;
    alice.clicks("Dismiss input warning").await?;
    alice.sees_that("dismisses the warning", |s| s["message"].is_null()).await?;
    alice.commits_text("latebud").await?;
    alice
        .sees_that("dismissal does not permit another late commit", |s| {
            s["message"].as_str().is_some_and(|s| s.starts_with("Input not sent")) && !s.to_string().contains("latebud")
        })
        .await?;
    alice.composes("finished").await?;
    alice.commits_text("finished").await?;
    alice.sees_that("confirmation clears the warning", |s| s["message"].is_null()).await?;
    alice.commits_text("-42").await?;
    alice.types(shared, "\r").await?;
    kai.sees(shared, "finished-42").await?;
    kai.sees_that("receives no private input after Hide", private).await?;
    Ok(())
}

async fn check_transfers(alice: &Person, kai: &Person, shared: &Terminal, here: &Terminal) -> Result<()> {
    alice.does("panel.open", &[]).await?;
    alice.clicks("Access").await?;
    alice.goes_to_the_pane_of(shared).await?;
    alice.selects_first_word(shared).await?;
    alice.clicks("Share selected text").await?;
    alice.sees_button("Confirm send").await?;
    alice.clicks("Confirm send").await?;
    alice
        .sees_that("captures only the selection", |s| {
            s["panel"]["components"][1]["value"] == "Selection"
                && s["panel"]["components"][2]["value"].as_str().is_some_and(|v| matches!(v, "ready" | "ready-42"))
        })
        .await?;
    alice.commits_text("privatebud").await?;
    alice
        .sees_that("keeps keyboard focus inside the panel", |s| {
            s["panel"]["components"][1]["value"] == "Selectionprivatebud"
        })
        .await?;
    alice.clicks("Access").await?;
    alice.clicks("Revoke selected text").await?;
    alice.sees_that("cannot send after revocation", |s| !s.to_string().contains("Share selected text")).await?;
    alice.clicks("Back").await?;
    alice.clicks("Hide").await?;
    alice.types(shared, "after-capture-91\r").await?;
    kai.sees(shared, "after-capture-91").await?;
    kai.sees_that("sees the later marker without private edits", |s| {
        s.to_string().contains("after-capture-91") && private(s)
    })
    .await?;
    alice.does("panel.open", &[]).await?;
    alice.clicks("Access").await?;
    alice.goes_to_the_pane_of(here).await?;
    alice.clicks("Share project name").await?;
    alice.clicks("Confirm send").await?;
    alice
        .sees_that("shares only a project basename", |s| {
            s["panel"]["components"][1]["value"] == "panel-orchard" && s["panel"]["components"][2]["value"] == ""
        })
        .await?;
    alice.clicks("Access").await?;
    alice.clicks("Revoke project name").await?;
    alice.sees_that("closes the project grant", |s| !s.to_string().contains("Share project name")).await?;
    Ok(())
}

async fn install_and_edit(alice: &Person) -> Result<()> {
    alice.does("jump", &[]).await?;
    for key in ["p", "a", "n", "e", "l"] {
        alice.presses(key).await?;
    }
    alice.sees_that("finds Private panel", |s| s["jump"]["items"][0]["title"] == "Private panel").await?;
    alice.presses("Enter").await?;
    alice.clicks("Review release").await?;
    alice.sees_button("Install anyway").await?;
    shot(alice, "install").await?;
    alice.clicks("Allow saving on this device").await?;
    alice.clicks("Allow project name").await?;
    alice.clicks("Allow selected text").await?;
    alice.clicks("Install anyway").await?;
    alice.sees_that("sees the fixture's native editor", |s| s["panel"]["turn"] == 0).await?;
    alice.commits_text("Sketch the garde").await?;
    alice.clicks("Save note").await?;
    alice.sees_button("Ideas · Sketch the garde").await?;
    alice.presses("n").await?;
    alice.presses("Tab").await?;
    alice.commits_text("Moonlight").await?;
    alice.presses("Enter").await?;
    alice.commits_text("Lanterns").await?;
    alice.presses("Up").await?;
    alice.presses("Down").await?;
    alice.presses("Backspace").await?;
    alice.presses("s").await?;
    Ok(())
}

async fn second_note(alice: &Person) -> Result<()> {
    alice.composes("oldcard").await?;
    alice.clicks("New note").await?;
    alice.sees_that("opens a blank note", |s| s["panel"]["components"][2]["value"] == "").await?;
    alice.composes("").await?;
    alice.commits_text("oldcard").await?;
    alice.composes("lanterns").await?;
    alice.commits_text("Hang paper lanterns").await?;
    alice.clicks("Save note").await?;
    alice.sees_button("Ideas · Hang paper lanterns").await?;
    alice.clicks("Done · Sketch the garden by moonlight").await?;
    alice
        .sees_that("reselects the original note in Done", |s| {
            s["panel"]["components"][1]["value"] == "Sketch the garden by moonlight"
                && s["panel"]["components"][2]["value"] == "Moonlight\nLanterns"
                && s["panel"]["components"][3]["items"][1]["label"] == "Move to Ideas"
        })
        .await?;
    shot(alice, "notebook").await
}

fn private(state: &serde_json::Value) -> bool {
    let shown = state.to_string().to_ascii_lowercase();
    state["panel"].is_null()
        && ["sketch", "garden", "moonlight", "lanterns", "privatebud", "latebud", "oldcard", "に"]
            .iter()
            .all(|word| !shown.contains(word))
}

async fn shot(person: &Person, name: &str) -> Result<()> {
    if let Some(dir) = std::env::var_os("YORI_SHOTS") {
        person.takes_a_shot(&std::path::PathBuf::from(dir).join(format!("{name}.png")), None).await?;
    }
    Ok(())
}

#[test]
fn observer_rejects_private_fragments_even_before_a_later_marker() {
    for word in ["Moonlight", "Sketch", "privatebud", "latebud", "oldcard", "Lanterns", "に"] {
        assert!(!private(&serde_json::json!({"screen":format!("{word} after-capture-91")})), "{word}");
    }
}
