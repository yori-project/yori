//! Settings → Quick actions UI, custom icons, draft protection (S-215), and
//! Jump anywhere (`⌘K`) + multi-window live reload (S-216).

use crate::prelude::*;

async fn alice_at_a_shell(w: &mut World) -> Result<(Machine, Person, Terminal)> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&work).await?;
    alice.goes_to_the_pane_of(&work).await?;
    Ok((laptop, alice, work))
}

async fn open_quick_actions_settings(alice: &Person) -> Result<()> {
    alice.presses("cmd-,").await?;
    alice.sees_button("Settings: Quick actions").await?;
    alice.clicks("Settings: Quick actions").await?;
    alice.sees_button("Make your own quick action").await
}

/// S-215: Settings → Quick actions UI: live preview, snippet icon/tint picker,
/// hand-written snippet id assignment, custom SVG validation, adding,
/// reordering, removing and resetting with undo, delete confirmation, and
/// unsaved-draft protection.
#[scenario(id = "S-215", tags = ["app"])]
async fn settings_quick_actions_ui_preview_icons_and_draft_guard(w: &mut World) -> Result<()> {
    let (_laptop, alice, _work) = alice_at_a_shell(w).await?;
    // Hand-written snippet WITHOUT an `id`: saving a quick action referencing
    // it must assign an `id` in snippets.toml first (M5v open question 7A).
    alice.leaves_in_the_snippets_file("[[snippet]]\nname = \"Checks\"\ncommand = \"echo checks-ok\"\n").await?;
    alice.sees_snippets(&[("Checks", "echo checks-ok")]).await?;

    open_quick_actions_settings(&alice).await?;
    draft_snippet_action_and_check_preview(&alice).await?;
    create_the_drafted_action(&alice).await?;
    verify_custom_icon_bounds_and_upload(&alice).await?;
    verify_panel_reorder_remove_add_reset(&alice).await?;
    verify_delete_confirm_and_draft_guard(&alice).await
}

async fn draft_snippet_action_and_check_preview(alice: &Person) -> Result<()> {
    alice.clicks("Make your own quick action").await?;
    alice.sees_that("a new action's form has the keys", |s| s["quick_actions"]["form"]["new"] == true).await?;
    alice.commits_text("Run checks").await?;
    alice.clicks("Target: Checks · snippet").await?;
    alice.clicks("Target option: Checks · snippet").await?;
    picks_the_blue_rocket(alice).await?;
    alice
        .sees_that("the picture shows the draft with rocket/blue before it is created", |s| {
            s["quick_actions"]["form"]["icon"] == "rocket"
                && s["quick_actions"]["form"]["tint"] == "blue"
                && s["quick_actions"]["items"].as_array().is_some_and(Vec::is_empty)
                && s["quick_actions"]["preview"].as_array().is_some_and(|p| p.iter().any(|b| b["name"] == "Run checks"))
        })
        .await
}

async fn picks_the_blue_rocket(alice: &Person) -> Result<()> {
    alice.scrolls_the_panel_to("Icon: rocket").await?;
    alice.clicks("Icon: rocket").await?;
    alice.scrolls_the_panel_to("Tint: blue").await?;
    alice.clicks("Tint: blue").await
}

async fn create_the_drafted_action(alice: &Person) -> Result<()> {
    alice.scrolls_the_panel_to("Create quick action").await?;
    alice.clicks("Create quick action").await?;
    alice
        .sees_that("the action is made, selected, and the snippet has an id", |s| {
            s["quick_actions"]["form"]["new"] == false
                && s["quick_actions"]["items"].as_array().is_some_and(|i| i.iter().any(|a| a["label"] == "Run checks"))
                && s["snippets"]["items"][0]["id"].as_str().is_some_and(|id| !id.starts_with('~'))
        })
        .await
}

fn write_sample_icons() -> Result<(std::path::PathBuf, std::path::PathBuf, std::path::PathBuf)> {
    let dir = std::env::temp_dir().join(format!("yori-s203-icons-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let good = dir.join("deploy.svg");
    let bad = dir.join("broken.svg");
    std::fs::write(
        &good,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><rect x=\"4\" y=\"4\" width=\"16\" height=\"16\" rx=\"4\" fill=\"#c8f135\"/></svg>",
    )?;
    std::fs::write(&bad, "not an svg at all")?;
    Ok((dir, good, bad))
}

async fn verify_custom_icon_bounds_and_upload(alice: &Person) -> Result<()> {
    let (dir, good, bad) = write_sample_icons()?;
    alice.clicks("Quick action: Run checks").await?;
    alice.does("quick_action.add-icon", &[bad.to_string_lossy().as_ref()]).await?;
    alice
        .sees_that("invalid icon refused with error in form", |s| s["quick_actions"]["form"]["error"].is_string())
        .await?;
    alice.does("quick_action.add-icon", &[good.to_string_lossy().as_ref()]).await?;
    alice
        .sees_that("valid SVG copied and selected in draft", |s| {
            s["quick_actions"]["icons"].as_array().is_some_and(|i| i.iter().any(|f| f == "deploy.svg"))
                && s["quick_actions"]["form"]["icon"] == "deploy.svg"
        })
        .await?;
    let _ = std::fs::remove_dir_all(&dir);
    alice.sees_that("which is saved at once", |s| s["quick_actions"]["status"] == "saved").await?;
    anyhow::ensure!(alice.actions_file()?.contains("deploy.svg"), "the icon isn't in actions.toml");
    Ok(())
}

fn on_the_pane_bar(s: &serde_json::Value, wanted: &[&str]) -> bool {
    let rows = s["quick_actions"]["rows"].as_array();
    rows.is_some_and(|rows| rows.iter().map(|r| r["name"].as_str().unwrap_or_default()).eq(wanted.iter().copied()))
}

async fn verify_panel_reorder_remove_add_reset(alice: &Person) -> Result<()> {
    alice.clicks("Close the panel").await?;
    alice.clicks("Search actions to add").await?;
    alice.commits_text("changes").await?;
    alice.clicks("Add Changes").await?;
    alice.sees_that("Changes is added last", |s| on_the_pane_bar(s, &["Run checks", "Changes"])).await?;
    alice.clicks("Quick action: Changes").await?;
    // What isn't a snippet has its own icon.
    alice.sees_no_button_like("Icon: rocket").await?;
    alice.presses("alt-up").await?;
    alice.sees_that("the keys move it up", |s| on_the_pane_bar(s, &["Changes", "Run checks"])).await?;
    alice.clicks("Remove Changes from Pane bar").await?;
    alice.sees_that("it is off the pane bar", |s| on_the_pane_bar(s, &["Run checks"])).await?;
    alice.clicks("Undo that").await?;
    alice.sees_that("and back, undone", |s| on_the_pane_bar(s, &["Changes", "Run checks"])).await?;
    alice.scrolls_to("Reset Pane bar").await?;
    alice.clicks("Reset Pane bar").await?;
    alice.sees_that("reset, it has its default, nothing", |s| on_the_pane_bar(s, &[])).await?;
    alice.undoes().await?;
    alice.sees_that("a reset is undone too", |s| on_the_pane_bar(s, &["Changes", "Run checks"])).await
}

async fn verify_delete_confirm_and_draft_guard(alice: &Person) -> Result<()> {
    verify_delete_confirm(alice).await?;
    verify_unsaved_draft_guard(alice).await
}

async fn verify_delete_confirm(alice: &Person) -> Result<()> {
    alice.clicks_while_pointing_at("Quick action: Run checks", "Options for Run checks").await?;
    alice.clicks("Delete everywhere…").await?;
    alice
        .sees_that("Delete asks confirmation naming the action", |s| {
            s["prompt"]["text"].as_str().is_some_and(|t| t.contains("Run checks"))
        })
        .await?;
    alice.presses("enter").await?;
    alice
        .sees_that("Run checks deleted from actions.toml", |s| {
            s["quick_actions"]["items"].as_array().is_some_and(|i| !i.iter().any(|a| a["label"] == "Run checks"))
        })
        .await
}

async fn verify_unsaved_draft_guard(alice: &Person) -> Result<()> {
    alice.clicks("Make your own quick action").await?;
    alice.commits_text("Unsaved draft").await?;
    alice.clicks("Settings: General").await?;
    alice
        .sees_that("switching section asks to discard unsaved quick action", |s| {
            s["prompt"]["text"].as_str().is_some_and(|t| t.contains("Discard"))
        })
        .await?;
    alice.presses("escape").await?;
    alice
        .sees_that("cancelling keeps draft open", |s| {
            s["settings"]["section"] == "quick-actions" && s["quick_actions"]["form"]["label"] == "Unsaved draft"
        })
        .await?;
    alice.clicks("Settings: General").await?;
    alice.presses("enter").await?;
    alice
        .sees_that("confirming discards draft and switches section", |s| {
            s["settings"]["section"] == "general" && s["quick_actions"]["form"].is_null()
        })
        .await
}

/// S-216: Jump anywhere (`⌘K`) finds and runs user quick actions, keeps open
/// on dimmed actions, runs via `quick_action.run`, and live-reloads across windows.
#[scenario(id = "S-216", tags = ["app"])]
async fn jump_anywhere_runs_quick_actions_and_reloads_across_windows(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    let snippets = "[[snippet]]\nid = \"ok\"\nname = \"Say ok\"\ncommand = \"echo jumped-$((20+22))\"\n";
    let actions = "\
[[action]]\nid = \"say_ok\"\nlabel = \"Jump ok\"\nkind = \"snippet\"\nsnippet = \"ok\"\nin_pane = \"send\"\n\
[[action]]\nid = \"broken\"\nlabel = \"Broken jump\"\nkind = \"snippet\"\nsnippet = \"gone\"\nin_pane = \"send\"\n";
    alice.leaves_in_the_snippets_file(snippets).await?;
    alice.leaves_in_the_actions_file(actions).await?;
    alice.sees_quick_actions(&["Jump ok", "Broken jump"]).await?;

    run_ready_and_dimmed_in_jump(&alice, &work).await?;
    verify_command_and_multi_window_reload(&alice, &work, actions).await
}

async fn run_ready_and_dimmed_in_jump(alice: &Person, work: &Terminal) -> Result<()> {
    alice.presses("cmd-k").await?;
    alice.commits_text("Jump ok").await?;
    alice
        .sees_that("Jump lists Jump ok as quick_action", |s| {
            s["jump"]["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|x| x["kind"] == "quick_action" && x["title"] == "Jump ok"))
        })
        .await?;
    alice.presses("enter").await?;
    alice.sees_that("Jump closes after running", |s| s["jump"].is_null()).await?;
    alice.sees(work, "jumped-42").await?;
    alice.sees_once(work, "jumped-42").await?;

    // Dimmed quick action keeps Jump open and shows why.
    alice.presses("cmd-k").await?;
    alice.commits_text("Broken jump").await?;
    alice.sees_that("Jump lists dimmed quick action", |s| s["jump"]["items"][0]["title"] == "Broken jump").await?;
    alice.presses("enter").await?;
    alice
        .sees_that("picking dimmed action keeps Jump open with reason", |s| {
            s["jump"].is_object() && s["message"].as_str().is_some_and(|m| m.contains("Snippet 'gone' not found"))
        })
        .await?;
    alice.presses("escape").await
}

async fn verify_command_and_multi_window_reload(alice: &Person, work: &Terminal, actions: &str) -> Result<()> {
    // Direct `quick_action.run` command.
    alice.does("quick_action.run", &["say_ok"]).await?;
    alice.types(work, "echo after-cmd\r").await?;
    alice.sees(work, "after-cmd").await?;

    // Open a second window, open Jump there, and edit `actions.toml` by hand:
    // both windows live-reload immediately.
    alice.does("window.new", &[]).await?;
    alice.presses("cmd-k").await?;
    let updated = actions.replace("Jump ok", "Live reloaded");
    alice.leaves_in_the_actions_file(&updated).await?;
    alice
        .sees_that("second window Jump live-reloads renamed quick action", |s| {
            s["jump"]["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|x| x["kind"] == "quick_action" && x["title"] == "Live reloaded"))
        })
        .await
}
