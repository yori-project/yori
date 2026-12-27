//! Quick actions on the pane bar: inline action track, active toggle highlights,
//! narrow-pane `⚡` popover collapse, snippet send/split execution, shared-pane
//! driving checks, unavailable targets, and extension toggle/review.

use super::app::kai_edits_api;
use crate::prelude::*;

const NOTEBOOK: &str = "https://github.com/yori-project/yori-notebook-plugin";

const PASTING_SHELL: &str = if cfg!(target_os = "macos") {
    "clear; PS1='$ ' exec zsh -f\r"
} else {
    "clear; PS1='$ ' exec bash --norc --noprofile\r"
};

/// Alice, in her app on `laptop`, showing the shell `work` started there.
async fn alice_at_a_shell(w: &mut World) -> Result<(Machine, Person, Terminal)> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&work).await?;
    alice.goes_to_the_pane_of(&work).await?;
    Ok((laptop, alice, work))
}

fn pane_bar_button<'a>(s: &'a serde_json::Value, id: &str) -> Option<&'a serde_json::Value> {
    s["quick_actions"]["pane_bar"].as_array()?.iter().find(|b| b["id"] == id)
}

/// S-209: pane bar quick actions render inline with active toggle highlight, fold into `⚡` when narrow, and auto-close when room returns.
#[scenario(id = "S-209", tags = ["app"])]
async fn pane_bar_quick_actions_inline_lit_and_narrow_collapse(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    let actions = "\
[[action]]\nid = \"folders\"\nlabel = \"Folders\"\nkind = \"panel\"\npanel = \"folders\"\n\
[[action]]\nid = \"chat\"\nlabel = \"Chat\"\nkind = \"panel\"\npanel = \"chat\"\n\
[[action]]\nid = \"changes\"\nlabel = \"Changes\"\nkind = \"panel\"\npanel = \"changes\"\n\
[[action]]\nid = \"worktrees\"\nlabel = \"Worktrees\"\nkind = \"panel\"\npanel = \"worktrees\"\n\
[[action]]\nid = \"history\"\nlabel = \"History\"\nkind = \"panel\"\npanel = \"history\"\n\
[[action]]\nid = \"settings\"\nlabel = \"My settings\"\nkind = \"panel\"\npanel = \"settings\"\n\
[surfaces]\npane_bar = [\"folders\", \"chat\", \"changes\", \"worktrees\", \"history\", \"settings\"]\n";
    alice.leaves_in_the_actions_file(actions).await?;
    alice.sees_buttons_in_a_row(&["Folders", "Chat", "Changes", "Worktrees", "History", "My settings"]).await?;

    toggle_lit_highlights(&alice).await?;
    narrow_pane_collapses_to_popover(&alice, &work).await
}

async fn toggle_lit_highlights(alice: &Person) -> Result<()> {
    alice.clicks("Folders").await?;
    alice
        .sees_that("Folders button is lit while open", |s| {
            pane_bar_button(s, "folders").is_some_and(|b| b["lit"] == true)
        })
        .await?;
    alice.clicks("Folders").await?;
    alice
        .sees_that("Folders button dims when closed", |s| {
            pane_bar_button(s, "folders").is_some_and(|b| b["lit"] == false)
        })
        .await
}

async fn narrow_pane_collapses_to_popover(alice: &Person, work: &Terminal) -> Result<()> {
    let _right = alice.splits(work).await?;
    alice.sees_button("Quick actions (6)").await?;
    alice.clicks("Quick actions (6)").await?;
    alice
        .sees_that("pane bar popover lists all 6 actions", |s| {
            s["quick_actions"]["more"]["surface"] == "pane_bar"
                && s["quick_actions"]["more"]["items"].as_array().is_some_and(|i| i.len() == 6)
        })
        .await?;
    alice.does("pane.zoom", &[]).await?;
    alice.sees_that("zooming back closes the ⚡ popover", |s| s["quick_actions"]["more"].is_null()).await?;
    alice.sees_buttons_in_a_row(&["Folders", "Chat", "Changes", "Worktrees", "History", "My settings"]).await
}

/// S-211: pane bar snippet actions send via M5u rules (single input + bracketed paste guard) or open splits for snippets and agents.
#[scenario(id = "S-211", tags = ["app"])]
async fn pane_bar_snippets_send_or_split_following_m5u_rules(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    let snippets = "\
[[snippet]]\nid = \"one\"\nname = \"Say one\"\ncommand = \"echo sent-$((20+22))\"\n\
[[snippet]]\nid = \"two\"\nname = \"Both lines\"\ncommand = \"echo first-$((1+1))\\necho second-$((2+2))\"\n\
[[snippet]]\nid = \"split_cmd\"\nname = \"Split check\"\ncommand = \"echo split-ok-$((3+4)); exit 5\"\n";
    let actions = "\
[[action]]\nid = \"send_one\"\nlabel = \"Send one\"\nkind = \"snippet\"\nsnippet = \"one\"\nin_pane = \"send\"\n\
[[action]]\nid = \"send_two\"\nlabel = \"Send two\"\nkind = \"snippet\"\nsnippet = \"two\"\nin_pane = \"send\"\n\
[[action]]\nid = \"split_snip\"\nlabel = \"Split snippet\"\nkind = \"snippet\"\nsnippet = \"split_cmd\"\nin_pane = \"split-right\"\n\
[[action]]\nid = \"split_agent\"\nlabel = \"Split agent\"\nkind = \"agent\"\nagent = \"favourite\"\nin_pane = \"split-down\"\n\
[surfaces]\npane_bar = [\"send_one\", \"send_two\", \"split_snip\", \"split_agent\"]\n";
    alice.leaves_in_the_snippets_file(snippets).await?;
    alice.leaves_in_the_actions_file(actions).await?;
    alice.sees_placed("pane_bar", &["send_one", "send_two", "split_snip", "split_agent"]).await?;
    alice.sees_button("Send one: echo sent-$((20+22))").await?;

    verify_send_rules(&alice, &work).await?;
    verify_split_launches(&alice).await
}

async fn verify_send_rules(alice: &Person, work: &Terminal) -> Result<()> {
    alice.clicks("Send one: echo sent-$((20+22))").await?;
    alice.sees(work, "sent-42").await?;
    alice.sees_once(work, "sent-42").await?;

    alice
        .clicks("Send two: this snippet has several lines, and sh doesn't take a paste as one: it would run in parts")
        .await?;
    alice
        .sees_that("multiline send refused without bracketed paste", |s| {
            s["message"].as_str().is_some_and(|m| m.contains("several lines"))
        })
        .await?;

    alice.types(work, PASTING_SHELL).await?;
    alice.types(work, "echo paste-ready\r").await?;
    alice.sees(work, "paste-ready").await?;
    alice.clicks("Send two: echo first-$((1+1))…").await?;
    alice.sees(work, "second-4").await?;
    alice.sees_once(work, "first-2").await
}

async fn verify_split_launches(alice: &Person) -> Result<()> {
    alice.clicks("Split snippet: echo split-ok-$((3+4)); exit 5").await?;
    alice.sees_a_command_ended(5, "split-ok-7").await?;
    alice.sees_panes(2).await?;
    alice.sees_button("Quick actions (4)").await?;
    alice.clicks("Quick actions (4)").await?;
    alice.clicks("Split agent").await?;
    alice.sees_panes(3).await
}

/// S-212: shared pane watching/viewer state dims send-to-pane snippets with Q8 words while keeping view-only panels enabled.
#[scenario(id = "S-212", tags = ["app", "network"])]
async fn shared_pane_watching_dims_send_snippets_while_panels_stay_ready(w: &mut World) -> Result<()> {
    let (_studio, api, alice, kai) = kai_edits_api(w).await?;
    let snippets = "[[snippet]]\nid = \"leak\"\nname = \"Leak\"\ncommand = \"echo leaked-$((5+5))\"\n";
    let actions = "\
[[action]]\nid = \"send_leak\"\nlabel = \"Send leak\"\nkind = \"snippet\"\nsnippet = \"leak\"\nin_pane = \"send\"\n\
[[action]]\nid = \"changes\"\nlabel = \"Changes\"\nkind = \"panel\"\npanel = \"changes\"\n\
[[action]]\nid = \"settings\"\nlabel = \"My settings\"\nkind = \"panel\"\npanel = \"settings\"\n\
[surfaces]\npane_bar = [\"send_leak\", \"changes\", \"settings\"]\n";
    for person in [&alice, &kai] {
        person.leaves_in_the_snippets_file(snippets).await?;
        person.leaves_in_the_actions_file(actions).await?;
    }
    kai.goes_to_the_pane_of(&api).await?;
    kai_watching_sees_send_dimmed(&kai).await?;
    owner_watching_keeps_changes_enabled(&alice, &kai, &api).await?;
    viewer_sees_viewers_cant_drive(&alice, &kai, &api).await
}

async fn kai_watching_sees_send_dimmed(kai: &Person) -> Result<()> {
    kai.sees_that("editor watching sees send dimmed with Q8 words", |s| {
        let send = pane_bar_button(s, "send_leak");
        let settings = pane_bar_button(s, "settings");
        send.and_then(|b| b["dimmed"].as_str()).is_some_and(|w| w.contains("drives — ask or take control to send"))
            && settings.is_some_and(|b| b["dimmed"].is_null())
    })
    .await?;
    kai.clicks("Send leak: laptop drives — ask or take control to send").await?;
    kai.sees_that("clicking dimmed send reports the Q8 reason", |s| {
        s["message"].as_str().is_some_and(|m| m.contains("drives — ask or take control to send"))
    })
    .await
}

async fn owner_watching_keeps_changes_enabled(alice: &Person, kai: &Person, api: &Terminal) -> Result<()> {
    kai.clicks_on_the_pane(api, "Ask to drive").await?;
    alice.sees_the_card(api, "kai").await?;
    alice.presses("cmd-y").await?;
    kai.drives(api).await?;
    alice.is_watching(api).await?;
    alice
        .sees_that("owner watching sees send dimmed but Changes ready", |s| {
            let send = pane_bar_button(s, "send_leak");
            let changes = pane_bar_button(s, "changes");
            send.and_then(|b| b["dimmed"].as_str()).is_some_and(|w| w.contains("drives — ask or take control to send"))
                && changes.is_some_and(|b| b["dimmed"].is_null())
        })
        .await?;
    alice.clicks("Changes").await?;
    alice
        .sees_that("Changes tab opened while watching", |s| {
            s["tabs"].as_array().is_some_and(|t| t.iter().any(|t| t["kind"] == "changes"))
        })
        .await?;
    alice.goes_to_the_pane_of(api).await
}

async fn viewer_sees_viewers_cant_drive(alice: &Person, kai: &Person, api: &Terminal) -> Result<()> {
    alice.does("session.share", &[]).await?;
    alice.scrolls_to("Role of kai: Watch only").await?;
    alice.clicks("Role of kai: Watch only").await?;
    alice.presses("escape").await?;
    kai.sees_that("viewer sees viewers can't drive", |s| {
        pane_bar_button(s, "send_leak").and_then(|b| b["dimmed"].as_str()) == Some("viewers can't drive")
    })
    .await?;
    alice.types(api, "echo clean-$((6+6))\r").await?;
    alice.sees(api, "clean-12").await?;
    alice.never_sees_on_the_pane(api, "leaked-").await
}

/// S-213: unavailable targets dim with reasons (missing snippet, not installed, offline machine) and `machines` hides on other hosts.
#[scenario(id = "S-213", tags = ["app", "network"])]
async fn unavailable_targets_dim_or_hide_by_machine_and_missing_snippet(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    let deploy = bob.start(&build, "deploy", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;

    let actions = "\
[[action]]\nid = \"missing_snip\"\nlabel = \"Missing\"\nkind = \"snippet\"\nsnippet = \"gone\"\n\
[[action]]\nid = \"ghost\"\nlabel = \"Ghost\"\nkind = \"agent\"\nagent = \"ghost\"\n\
[[action]]\nid = \"build_only\"\nlabel = \"Build only\"\nkind = \"panel\"\npanel = \"worktrees\"\nmachines = [\"build\"]\n\
[[action]]\nid = \"settings\"\nlabel = \"My settings\"\nkind = \"panel\"\npanel = \"settings\"\n\
[surfaces]\npane_bar = [\"missing_snip\", \"ghost\", \"build_only\", \"settings\"]\nnew_tab_menu = [\"missing_snip\", \"ghost\", \"build_only\"]\n";
    alice.leaves_in_the_actions_file(actions).await?;

    check_laptop_hides_build_only(&alice).await?;
    check_build_and_partition(&alice, w, &laptop, &build, &deploy).await
}

async fn check_laptop_hides_build_only(alice: &Person) -> Result<()> {
    alice
        .sees_that("laptop hides build_only and dims missing snippet + ghost", |s| {
            pane_bar_button(s, "build_only").is_none()
                && pane_bar_button(s, "missing_snip").and_then(|b| b["dimmed"].as_str())
                    == Some("Snippet 'gone' not found")
                && pane_bar_button(s, "ghost").and_then(|b| b["dimmed"].as_str()).is_some_and(|w| w.contains("ghost"))
        })
        .await
}

async fn check_build_and_partition(
    alice: &Person,
    w: &World,
    laptop: &Machine,
    build: &Machine,
    deploy: &Terminal,
) -> Result<()> {
    alice.opens_session(deploy).await?;
    alice.goes_to_the_pane_of(deploy).await?;
    alice
        .sees_that("build pane shows build_only ready", |s| {
            pane_bar_button(s, "build_only").is_some_and(|b| b["dimmed"].is_null())
        })
        .await?;
    let link = w.net().between(laptop, build)?;
    link.partition()?;
    alice.sees_machine(build, MachineState::NotAnswering).within(Duration::from_secs(15)).await?;
    alice
        .sees_that("offline build dims remote actions while local settings stays ready", |s| {
            pane_bar_button(s, "build_only")
                .and_then(|b| b["dimmed"].as_str())
                .is_some_and(|w| w.contains("isn't answering"))
                && pane_bar_button(s, "settings").is_some_and(|b| b["dimmed"].is_null())
        })
        .await?;
    link.heal()?;
    Ok(())
}

/// S-214: an extension quick action on the pane bar stops at review when unapproved, and toggles open/hidden with draft kept once approved.
#[scenario(id = "S-214", tags = ["app", "network"])]
async fn extension_quick_action_toggles_approved_and_reviews_unapproved(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    let actions = "\
[[action]]\nid = \"notebook\"\nlabel = \"Notebook\"\nkind = \"extension\"\nextension = \"yori-project/yori-notebook-plugin\"\n\
[surfaces]\npane_bar = [\"notebook\"]\n";
    alice.leaves_in_the_actions_file(actions).await?;
    alice.sees_placed("pane_bar", &["notebook"]).await?;
    alice.sees_button("Notebook").await?;

    // Uninstalled: clicking stops at Settings → Extensions review (never bypasses M10f).
    alice.clicks("Notebook").await?;
    alice
        .sees_that("uninstalled extension stops at Settings review", |s| {
            s["settings"]["section"] == "extensions" && s["panel"].is_null()
        })
        .await?;

    approve_notebook(&alice).await?;
    alice.goes_to_the_pane_of(&work).await?;
    verify_pane_bar_toggle(&alice, &work).await
}

async fn approve_notebook(alice: &Person) -> Result<()> {
    alice.clicks("Install from URL").await?;
    alice.sees_button("Repository").await?;
    alice.commits_text(NOTEBOOK).await?;
    alice.clicks("Review release").await?;
    alice.sees_button("Install anyway").await?;
    alice.clicks("Allow saving on this device").await?;
    alice.clicks("Install anyway").await?;
    alice.sees_that("Notebook opens once approved", |s| s["panel"]["turn"] == 0).await?;
    alice.commits_text("Kept draft").await?;
    alice.sees_that("draft is in Notebook", |s| s["panel"]["components"][1]["value"] == "Kept draft").await
}

async fn verify_pane_bar_toggle(alice: &Person, work: &Terminal) -> Result<()> {
    alice
        .sees_that("Notebook button is lit while shown", |s| {
            pane_bar_button(s, "notebook").is_some_and(|b| b["lit"] == true)
        })
        .await?;
    alice.clicks("Notebook").await?;
    alice
        .sees_that("second click hides Notebook and unlights button", |s| {
            s["panel"].is_null() && pane_bar_button(s, "notebook").is_some_and(|b| b["lit"] == false)
        })
        .await?;
    alice.types(work, "echo after-hide\r").await?;
    alice.sees(work, "after-hide").await?;
    alice.clicks("Notebook").await?;
    alice
        .sees_that("third click restores Notebook with draft intact", |s| {
            s["panel"]["components"][1]["value"] == "Kept draft"
                && pane_bar_button(s, "notebook").is_some_and(|b| b["lit"] == true)
        })
        .await
}
