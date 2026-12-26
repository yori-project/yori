//! Settings → Quick actions by dragging: into groups, out of them and
//! between them, two put together, and off the surface; each undone (S-218).

use crate::prelude::*;

const ACTIONS: &str = "\
[[action]]
id = \"tools\"
label = \"Tools\"
kind = \"group\"
items = [\"panel:changes\", \"panel:history\"]

[[action]]
id = \"more\"
label = \"More\"
kind = \"group\"
items = [\"panel:chat\"]

[surfaces]
top_bar = [\"tools\", \"panel:worktrees\", \"panel:settings\", \"more\"]
pin = []
";

/// What the list says, a group's entries as `Group/Name`.
async fn sees_the_list(alice: &Person, wanted: &[&str]) -> Result<()> {
    let wanted: Vec<String> = wanted.iter().map(ToString::to_string).collect();
    alice
        .sees_that(&format!("the list is {wanted:?}"), move |s| {
            let word = |r: &serde_json::Value| match (r["group"].as_str(), r["name"].as_str().unwrap_or_default()) {
                (Some(group), name) => format!("{group}/{name}"),
                (None, name) => name.to_string(),
            };
            s["quick_actions"]["rows"].as_array().is_some_and(|rows| rows.iter().map(word).eq(wanted.iter().cloned()))
        })
        .await
}

const START: [&str; 7] = ["Tools", "Tools/Changes", "Tools/History", "Worktrees", "Settings", "More", "More/Chat"];

/// S-218: Quick actions dragged in Settings: out of a group, between groups, together into a new one named at once, off the surface and from what can be added; what a group has is refused saying why, Escape puts a drag back, a closed group opens under one, and undo brings back the file as it was.
#[scenario(id = "S-218", tags = ["app"])]
async fn quick_actions_are_dragged_between_groups_and_undone(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    opens_the_top_bars_list(&alice).await?;

    moves_between_groups(&alice).await?;
    makes_a_group_of_two(&alice).await?;
    drags_that_go_nowhere_change_nothing(&alice).await?;
    removes_and_adds(&alice).await?;
    undoes_it_all(&alice).await
}

async fn opens_the_top_bars_list(alice: &Person) -> Result<()> {
    alice.opens_app().await?;
    alice.leaves_in_the_actions_file(ACTIONS).await?;
    alice.sees_quick_actions(&["Tools", "More"]).await?;
    alice.presses("cmd-,").await?;
    alice.sees_button("Settings: Quick actions").await?;
    alice.clicks("Settings: Quick actions").await?;
    alice.clicks("Surface: Top bar").await?;
    sees_the_list(alice, &START).await?;
    // The whole list in view, to drag from one end of it to the other.
    alice.scrolls_to("Add an action to More").await
}

async fn moves_between_groups(alice: &Person) -> Result<()> {
    let (changes, chat) = ("Quick action: Changes in Tools", "Quick action: Chat in More");
    alice.drops_on(changes, chat, Part::Bottom, "Into More, after Chat").await?;
    sees_the_list(alice, &["Tools", "Tools/History", "Worktrees", "Settings", "More", "More/Chat", "More/Changes"])
        .await?;
    let (history, settings) = ("Quick action: History in Tools", "Quick action: Settings");
    alice.drops_on(history, settings, Part::Top, "Out of Tools, after Worktrees").await?;
    sees_the_list(alice, &["Tools", "Worktrees", "History", "Settings", "More", "More/Chat", "More/Changes"]).await?;
    // Within its group.
    alice.drops_on("Quick action: Changes in More", chat, Part::Top, "First").await?;
    sees_the_list(alice, &["Tools", "Worktrees", "History", "Settings", "More", "More/Changes", "More/Chat"]).await
}

async fn makes_a_group_of_two(alice: &Person) -> Result<()> {
    let (worktrees, history) = ("Quick action: Worktrees", "Quick action: History");
    alice.drops_on(worktrees, history, Part::Middle, "New group with History").await?;
    alice.sees_that("the new group is selected", |s| s["quick_actions"]["form"]["kind"] == "group").await?;
    alice.commits_text("Trees").await?;
    let grouped =
        ["Tools", "Trees", "Trees/History", "Trees/Worktrees", "Settings", "More", "More/Changes", "More/Chat"];
    sees_the_list(alice, &grouped).await
}

async fn drags_that_go_nowhere_change_nothing(alice: &Person) -> Result<()> {
    let before = alice.actions_file()?;
    puts_a_drag_back(alice).await?;
    is_refused_what_a_group_has(alice).await?;
    opens_a_closed_group(alice).await?;
    anyhow::ensure!(alice.actions_file()? == before, "a drag that went nowhere changed actions.toml");
    Ok(())
}

async fn puts_a_drag_back(alice: &Person) -> Result<()> {
    // A group goes between entries, never into another group.
    let held = alice.drags_over("Quick action: Tools", "Quick action: Settings", Part::Top, "After Trees").await?;
    alice.presses("escape").await?;
    alice.sees_that("Escape puts it back", |s| s["drag"].is_null()).await?;
    alice.lets_go(held).await
}

/// What a group has already isn't added to it again.
async fn is_refused_what_a_group_has(alice: &Person) -> Result<()> {
    alice.clicks("Close the panel").await?;
    let last_tree = "Quick action: Worktrees in Trees";
    alice.clicks("Search actions to add").await?;
    alice.commits_text("worktrees").await?;
    alice.drops_on("Add Worktrees", last_tree, Part::Bottom, "Already in Trees").await?;
    alice.sees_that("it is said why", |s| s["quick_actions"]["said"] == "Already in Trees").await
}

/// Closed, a group opens under a drag that rests on it.
async fn opens_a_closed_group(alice: &Person) -> Result<()> {
    alice.clicks("Collapse More").await?;
    alice.sees_no_button_like("Quick action: Chat in More").await?;
    let held =
        alice.drags_over("Quick action: Settings", "Quick action: More", Part::Middle, "Into More, after Chat").await?;
    alice.sees_button("Quick action: Chat in More").await?;
    alice.presses("escape").await?;
    alice.lets_go(held).await
}

async fn removes_and_adds(alice: &Person) -> Result<()> {
    alice.drops_on("Quick action: Settings", "Search actions to add", Part::Middle, "Remove from Top bar").await?;
    let without = ["Tools", "Trees", "Trees/History", "Trees/Worktrees", "More", "More/Changes", "More/Chat"];
    sees_the_list(alice, &without).await?;
    alice.clicks("Search actions to add").await?;
    alice.presses("cmd-a").await?;
    alice.commits_text("settings").await?;
    // Straight into a group from what can be added.
    alice.drops_on("Add Settings", "Quick action: Chat in More", Part::Bottom, "Into More, after Chat").await?;
    let with = [&without[..], &["More/Settings"]].concat();
    sees_the_list(alice, &with).await
}

async fn undoes_it_all(alice: &Person) -> Result<()> {
    for _ in 0..7 {
        alice.undoes().await?;
    }
    sees_the_list(alice, &START).await?;
    anyhow::ensure!(alice.actions_file()? == ACTIONS, "undone, actions.toml isn't as it was");
    Ok(())
}
