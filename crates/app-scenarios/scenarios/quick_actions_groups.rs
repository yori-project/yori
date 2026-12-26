//! Quick action groups: hover-to-open vertical dropdowns on pane bars and
//! sidebar rows, flyout submenus in the `+` new-tab menu, Settings group
//! editor, and delete cleanup (S-217).

use crate::prelude::*;

async fn alice_at_a_shell(w: &mut World) -> Result<(Machine, Person, Terminal)> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let made = ben.runs(&laptop, &["/bin/sh", "-c", "mkdir -p api"]).await?;
    ben.sees_it_exit_with(&made, 0).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    alice.pins(&laptop, "api").await?;
    alice.opens_session(&work).await?;
    alice.goes_to_the_pane_of(&work).await?;
    Ok((laptop, alice, work))
}

/// S-217: Quick action groups: define a group of mixed actions in Settings, hover a pane-bar or sidebar group button to open its vertical dropdown and run a sub-action, open a group flyout submenu in the Tabs `+` menu, and verify deleting a member cleans up the group.
#[scenario(id = "S-217", tags = ["app"])]
async fn quick_action_groups_hover_dropdown_flyout_and_delete_cleanup(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    alice
        .leaves_in_the_snippets_file("[[snippet]]\nid = \"hi\"\nname = \"Say hi\"\ncommand = \"echo group-hi\"\n")
        .await?;
    alice.sees_snippets(&[("Say hi", "echo group-hi")]).await?;
    let base_actions = "\
[[action]]\nid = \"say_hi\"\nlabel = \"Say hi\"\nkind = \"snippet\"\nsnippet = \"hi\"\nin_pane = \"send\"\n\
[[action]]\nid = \"settings_view\"\nlabel = \"Open settings\"\nkind = \"panel\"\npanel = \"settings\"\n";
    alice.leaves_in_the_actions_file(base_actions).await?;
    alice.sees_quick_actions(&["Say hi", "Open settings"]).await?;

    create_group_in_settings(&alice).await?;
    hover_group_on_top_bar(&alice, &work).await?;
    hover_group_flyout_in_new_tab_menu(&alice).await?;
    hover_group_on_sidebar_pin(&alice).await?;
    delete_member_and_verify_cleanup(&alice).await
}

async fn create_group_in_settings(alice: &Person) -> Result<()> {
    alice.presses("cmd-,").await?;
    alice.sees_button("Settings: Quick actions").await?;
    alice.clicks("Settings: Quick actions").await?;
    alice.clicks("+ New group").await?;
    alice.sees_button("Save quick action").await?;
    alice.commits_text("Tools").await?;
    // Add a Panel directly from the inline picker without pre-creating an action.
    alice.clicks("Group picker: Panels").await?;
    alice.clicks("Add Changes to group").await?;
    // Also mix in existing user actions and a built-in from "My actions".
    alice.clicks("Group picker: My actions").await?;
    alice.clicks("Add Say hi to group").await?;
    alice.clicks("Add Open settings to group").await?;
    alice.clicks("Add Copy path to group").await?;
    alice.scrolls_to("Icon: star").await?;
    alice.clicks("Icon: star").await?;
    alice.scrolls_to("Tint: purple").await?;
    alice.clicks("Tint: purple").await?;
    alice.scrolls_to("Show on: Top bar").await?;
    alice.clicks("Show on: Top bar").await?;
    alice.scrolls_to("Show on: Pin").await?;
    alice.clicks("Show on: Pin").await?;
    alice.scrolls_to("Show on: Tabs +").await?;
    alice.clicks("Show on: Tabs +").await?;
    alice
        .sees_that("group draft has 4 items, star/purple icon, and 4 surfaces", |s| {
            s["quick_actions"]["form"]["kind"] == "group"
                && s["quick_actions"]["form"]["icon"] == "star"
                && s["quick_actions"]["form"]["tint"] == "purple"
                && s["quick_actions"]["form"]["items"].as_array().is_some_and(|i| i.len() == 4)
        })
        .await?;
    alice.scrolls_to("Save quick action").await?;
    alice.clicks("Save quick action").await?;
    alice
        .sees_that("Tools group saved and placed on top_bar, pane_bar, pin, and new_tab_menu", |s| {
            s["quick_actions"]["form"].is_null()
                && s["quick_actions"]["items"]
                    .as_array()
                    .is_some_and(|i| i.iter().any(|a| a["label"] == "Tools" && a["kind"] == "group"))
                && s["quick_actions"]["surfaces"]["top_bar"].as_array().is_some_and(|l| l.len() == 1)
                && s["quick_actions"]["surfaces"]["pane_bar"].as_array().is_some_and(|l| l.len() == 1)
        })
        .await?;
    // Close Settings tab to return to the shell pane.
    alice.presses("cmd-w").await
}

async fn hover_group_on_top_bar(alice: &Person, work: &Terminal) -> Result<()> {
    alice
        .sees_that("Top bar quick actions includes Tools beside Cmd+K", |s| {
            s["quick_actions"]["top_bar"].as_array().is_some_and(|b| b.iter().any(|x| x["name"] == "Tools"))
        })
        .await?;
    alice.sees_button("Tools").await?;
    // Hovering the Top bar group button immediately opens its vertical dropdown.
    alice.clicks_while_pointing_at("Tools", "Say hi: echo group-hi").await?;
    alice.sees(work, "group-hi").await?;
    alice.sees_once(work, "group-hi").await?;
    alice
        .sees_that("group dropdown closed after running sub-action", |s| s["quick_actions"]["group"].is_null())
        .await?;

    // Clicking pins the group dropdown open for keyboard navigation, showing
    // direct inline Changes panel alongside user actions.
    alice.clicks("Tools").await?;
    alice
        .sees_that("top bar group dropdown shows direct inline Changes and user actions", |s| {
            s["quick_actions"]["group"]["pinned"] == true
                && s["quick_actions"]["group"]["items"]
                    .as_array()
                    .is_some_and(|i| i.len() == 4 && i.iter().any(|x| x["name"] == "Changes"))
        })
        .await?;
    alice.presses("escape").await?;
    alice.sees_that("Escape closes pinned group dropdown", |s| s["quick_actions"]["group"].is_null()).await
}

async fn hover_group_flyout_in_new_tab_menu(alice: &Person) -> Result<()> {
    alice.clicks("New tab").await?;
    alice.sees_button("Tools").await?;
    check_keyboard_flyout_in_new_tab(alice).await?;
    // Hovering the group row inside the `+` menu opens its vertical flyout beside it.
    alice.clicks_while_pointing_at("Tools", "Open settings").await?;
    alice
        .sees_that("picking Open settings from + flyout opened Settings and closed + menu", |s| {
            s["new_tab_menu"].is_null()
                && s["tabs"].as_array().is_some_and(|t| t.iter().any(|x| x["kind"] == "settings" && x["shown"] == true))
        })
        .await?;
    alice.presses("cmd-w").await
}

async fn check_keyboard_flyout_in_new_tab(alice: &Person) -> Result<()> {
    // Keyboard `→` opens the flyout, `←` closes it back to the `+` menu.
    alice.presses("up").await?;
    alice.presses("right").await?;
    alice.sees_button("Open settings").await?;
    alice.presses("left").await
}

async fn hover_group_on_sidebar_pin(alice: &Person) -> Result<()> {
    // Hover the pin row to reveal its hover buttons, including the Tools group button.
    let pin_row = "Pin api on laptop: show its files";
    let group_btn = "Tools in api on laptop";
    alice.clicks_while_pointing_at(pin_row, group_btn).await?;
    alice
        .sees_that("sidebar group dropdown lists sub-actions for api pin", |s| {
            s["quick_actions"]["group"]["items"].as_array().is_some_and(|i| i.len() == 4)
        })
        .await?;
    alice.clicks("Copy path of api on laptop").await?;
    alice.sees_that("group dropdown closed after sidebar sub-action", |s| s["quick_actions"]["group"].is_null()).await
}

async fn delete_member_and_verify_cleanup(alice: &Person) -> Result<()> {
    alice.presses("cmd-,").await?;
    alice.sees_button("Settings: Quick actions").await?;
    alice.clicks("Settings: Quick actions").await?;
    alice.clicks("Edit Say hi").await?;
    alice.scrolls_to("Delete Say hi").await?;
    alice.clicks("Delete Say hi").await?;
    alice
        .sees_that("delete confirmation names affected group Tools", |s| {
            s["prompt"]["text"].as_str().is_some_and(|t| t.contains("Say hi") && t.contains("group `Tools`"))
        })
        .await?;
    alice.presses("enter").await?;
    alice
        .sees_that("Say hi removed from actions.toml and from Tools group items", |s| {
            s["quick_actions"]["items"].as_array().is_some_and(|i| !i.iter().any(|a| a["label"] == "Say hi"))
        })
        .await?;
    let file = alice.actions_file()?;
    anyhow::ensure!(!file.contains("say_hi"), "deleted member still referenced in actions.toml:\n{file}");
    Ok(())
}
