//! Quick actions: what a person has the app do with one press, kept in
//! `actions.toml` and placed where they want it.

use crate::prelude::*;

/// Alice, in her app on `laptop`.
async fn alice_at_her_app(w: &mut World) -> Result<(Machine, Person)> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    Ok((laptop, alice))
}

/// S-195: quick actions written by hand in the file show at once; one bad entry costs only itself, a broken file changes nothing, and the file is never written unasked.
#[scenario(id = "S-195", tags = ["app"])]
async fn quick_actions_written_by_hand_show_at_once_and_a_bad_file_costs_nothing(w: &mut World) -> Result<()> {
    let (_laptop, alice) = alice_at_her_app(w).await?;
    let defaults = ["builtin:open-editor", "builtin:new-terminal", "builtin:favourite-agent"];
    alice.sees_quick_actions(&[]).await?;
    alice.sees_placed("pin", &defaults).await?;

    let checks = "# Mine.\n[[action]]\nid = \"checks\"\nlabel = \"Run checks\"\nkind = \"snippet\"\nsnippet = \"s\"\n";
    let lists = "\n[surfaces]\nnew_tab_menu = [\"checks\"]\n\n[surfaces.sidebar]\npin = [\"checks\", \"builtin:new-terminal\"]\n";
    alice.leaves_in_the_actions_file(&format!("{checks}{lists}")).await?;
    alice.sees_quick_actions(&["Run checks"]).await?;
    alice.sees_placed("new_tab_menu", &["checks"]).await?;
    alice.sees_placed("pin", &["checks", "builtin:new-terminal"]).await?;
    alice.sees_placed("file", &["builtin:copy-path"]).await?;

    // An entry from a newer version is said with its line, and stays there.
    let newer = "\n[[action]]\nid = \"later\"\nlabel = \"Later\"\nkind = \"hologram\"\n";
    let file = format!("{checks}{newer}{lists}");
    alice.leaves_in_the_actions_file(&file).await?;
    alice.sees_the_problem("actions.toml line 11").await?;
    alice.sees_quick_actions(&["Run checks"]).await?;

    alice.leaves_in_the_actions_file(&format!("{file}\n[[action]\n")).await?;
    alice.sees_the_problem("actions.toml line 19").await?;
    alice.sees_quick_actions(&["Run checks"]).await?;
    alice.sees_placed("pin", &["checks", "builtin:new-terminal"]).await?;

    // Put right, it is read again, comments and all left as they were.
    let mended = file.replace("Run checks", "Run every check");
    alice.leaves_in_the_actions_file(&mended).await?;
    alice.sees_quick_actions(&["Run every check"]).await?;
    anyhow::ensure!(alice.actions_file()? == mended, "reading the quick actions wrote their file");
    Ok(())
}

/// The snippet both stories run: where it ran, and an exit code of its own.
const WHERE: &str =
    "[[snippet]]\nid = \"where\"\nname = \"Where\"\ncommand = \"echo ran-in-$(basename $PWD); exit 3\"\n";

/// The actions both stories place: [`WHERE`], an agent no catalog has, and
/// Settings.
const ACTIONS: &str = "[[action]]\nid = \"where\"\nlabel = \"Where am I\"\nkind = \"snippet\"\nsnippet = \"where\"\n\
    \n[[action]]\nid = \"ghost\"\nlabel = \"Ghost\"\nkind = \"agent\"\nagent = \"ghost\"\n\
    \n[[action]]\nid = \"settings\"\nlabel = \"My settings\"\nkind = \"panel\"\npanel = \"settings\"\n";

/// S-196: the sidebar's pin, folder and file rows show the person's quick actions in their order, four at most and the rest under `···`; one runs a snippet in a new terminal in the row's folder, one that can't run says why, and a list taken out of the file is the default again.
#[scenario(id = "S-196", tags = ["app"])]
async fn the_sidebars_rows_show_the_persons_quick_actions(w: &mut World) -> Result<()> {
    let (laptop, alice) = alice_at_her_app(w).await?;
    let lee = w.person("lee").owner_on(&laptop).await?;
    let made = lee.runs(&laptop, &["/bin/sh", "-c", "mkdir -p api && echo hello > notes.txt"]).await?;
    lee.sees_it_exit_with(&made, 0).await?;
    alice.pins(&laptop, "api").await?;
    a_pin_shows_its_actions(&alice).await?;
    folders_and_files_show_theirs(&alice).await
}

/// The snippet's command, as a button's label ends.
const COMMAND: &str = "echo ran-in-$(basename $PWD); exit 3";

async fn a_pin_shows_its_actions(alice: &Person) -> Result<()> {
    pin_default_and_dimmed_actions(alice).await?;
    pin_custom_list_and_overflow(alice).await?;
    pin_resets_when_list_removed(alice).await
}

async fn pin_default_and_dimmed_actions(alice: &Person) -> Result<()> {
    let (editor, terminal) = ("Open api in yori-fake-editor", "New terminal in api on laptop");
    let agent = "Start yori-fake-agent in api on laptop";
    alice.sees_buttons_in_a_row(&[editor, terminal, agent]).await?;
    alice.names_the_editor("gone-editor").await?;
    let why = "the editor setting names \"gone-editor\", which isn't an editor in the catalog";
    let dimmed = format!("Open api in the editor: {why}");
    alice.sees_buttons_in_a_row(&[&dimmed, terminal, agent]).await?;
    alice.clicks(&dimmed).await?;
    alice.sees_that("is told why", |s| s["message"].as_str().is_some_and(|m| m.contains("gone-editor"))).await
}

async fn pin_custom_list_and_overflow(alice: &Person) -> Result<()> {
    alice.leaves_in_the_snippets_file(WHERE).await?;
    let pin = "pin = [\"where\", \"builtin:copy-path\", \"ghost\", \"builtin:new-terminal\", \"settings\"]\n";
    alice.leaves_in_the_actions_file(&format!("{ACTIONS}\n[surfaces.sidebar]\n{pin}")).await?;
    let in_pin = format!("Where am I in api on laptop: {COMMAND}");
    let ghost = "Ghost in api on laptop: the catalog has no agent \"ghost\"";
    let more = "More quick actions for api on laptop";
    alice.sees_buttons_in_a_row(&[&in_pin, "Copy path of api on laptop", ghost, more]).await?;
    alice.sees_no_button_like("Start yori-fake-agent in api on laptop").await?;

    alice.clicks(more).await?;
    alice.sees_more_actions(&["New terminal", "My settings"]).await?;
    alice.presses("escape").await?;
    alice.sees_that("sees ··· closed", |s| s["quick_actions"]["more"].is_null()).await?;
    alice.clicks(more).await?;
    for key in ["down", "down", "enter"] {
        alice.presses(key).await?;
    }
    alice.sees_that("sees Settings", |s| s["settings"]["tab"].is_string()).await?;
    alice.clicks(&in_pin).await?;
    alice.sees_a_command_ended(3, "ran-in-api").await
}

async fn pin_resets_when_list_removed(alice: &Person) -> Result<()> {
    let (editor, terminal) = ("Open api in yori-fake-editor", "New terminal in api on laptop");
    let agent = "Start yori-fake-agent in api on laptop";
    alice.names_the_editor("yori-fake-editor").await?;
    alice.leaves_in_the_actions_file(ACTIONS).await?;
    alice.sees_buttons_in_a_row(&[editor, terminal, agent]).await?;
    alice.sees_no_button_like("More quick actions").await
}

async fn folders_and_files_show_theirs(alice: &Person) -> Result<()> {
    alice.does("machine.folders", &["laptop"]).await?;
    let (terminal, copy) = ("New terminal tab here: api on laptop", "Copy path of api on laptop");
    let copy_file = "Copy path of notes.txt on laptop";
    alice.sees_buttons_in_a_row(&["Unpin api on laptop", terminal, copy]).await?;
    alice.sees_button(copy_file).await?;

    let lists = "folder = [\"builtin:copy-path\", \"where\"]\nfile = [\"where\", \"builtin:copy-path\"]\n";
    alice.leaves_in_the_actions_file(&format!("{ACTIONS}\n[surfaces.sidebar]\n{lists}")).await?;
    let in_folder = format!("Where am I in api on laptop: {COMMAND}");
    let beside_file = format!("Where am I in the folder of notes.txt on laptop: {COMMAND}");
    alice.sees_buttons_in_a_row(&[copy, &in_folder]).await?;
    alice.sees_buttons_in_a_row(&[&beside_file, copy_file]).await?;
    alice.clicks(&beside_file).await?;
    alice.sees_a_command_ended(3, "ran-in-laptop").await?;

    alice.leaves_in_the_actions_file(ACTIONS).await?;
    alice.sees_buttons_in_a_row(&["Unpin api on laptop", terminal, copy]).await
}

/// S-198: the `+` menu lists the person's quick actions over a new terminal and the agents, numbered through both; Enter still opens a terminal, a digit runs the action it shows, one that can't run has no digit, and the last row leads to Settings.
#[scenario(id = "S-198", tags = ["app"])]
async fn the_new_tab_menu_lists_the_persons_quick_actions(w: &mut World) -> Result<()> {
    let (_laptop, alice) = alice_at_her_app(w).await?;
    new_tab_default_and_custom_rows(&alice).await?;
    let placed = "\n[surfaces]\nnew_tab_menu = [\"where\", \"ghost\", \"settings\"]\n";
    new_tab_dimmed_reload_and_digit(&alice, placed).await?;
    new_tab_without_agents_and_customise(&alice, placed).await
}

async fn new_tab_default_and_custom_rows(alice: &Person) -> Result<()> {
    let (terminal, agent, customise) = ("Terminal", "yori-fake-agent", "Customise quick actions…");
    alice.clicks("New tab").await?;
    alice.sees_the_new_tab_menu(&[(terminal, ""), (agent, "1"), (customise, "")], terminal).await?;
    alice.presses("escape").await?;

    alice.leaves_in_the_snippets_file(WHERE).await?;
    let placed = "\n[surfaces]\nnew_tab_menu = [\"where\", \"ghost\", \"settings\"]\n";
    alice.leaves_in_the_actions_file(&format!("{ACTIONS}{placed}")).await?;
    alice.sees_placed("new_tab_menu", &["where", "ghost", "settings"]).await?;
    alice.clicks("New tab").await?;
    let rows = [
        ("Where am I", "1"),
        ("Ghost", "not installed"),
        ("My settings", "2"),
        (terminal, ""),
        (agent, "3"),
        (customise, ""),
    ];
    alice.sees_the_new_tab_menu(&rows, terminal).await
}

async fn new_tab_dimmed_reload_and_digit(alice: &Person, placed: &str) -> Result<()> {
    let (terminal, agent, customise) = ("Terminal", "yori-fake-agent", "Customise quick actions…");
    let rows = [
        ("Where am I", "1"),
        ("Ghost", "not installed"),
        ("My settings", "2"),
        (terminal, ""),
        (agent, "3"),
        (customise, ""),
    ];
    alice.presses("up").await?;
    alice.presses("up").await?;
    alice.presses("enter").await?;
    alice.sees_that("is told why", |s| s["message"].as_str().is_some_and(|m| m.contains("ghost"))).await?;
    alice.sees_the_new_tab_menu(&rows, "Ghost").await?;

    alice.leaves_in_the_actions_file(&format!("{ACTIONS}{}", placed.replace("\"where\", ", ""))).await?;
    let fewer = [("Ghost", "not installed"), ("My settings", "1"), (terminal, ""), (agent, "2"), (customise, "")];
    alice.sees_the_new_tab_menu(&fewer, "Ghost").await?;
    alice.leaves_in_the_actions_file(&format!("{ACTIONS}{placed}")).await?;
    alice.sees_the_new_tab_menu(&rows, "Ghost").await?;

    alice.presses("1").await?;
    alice.sees_that("sees the menu closed", |s| s["new_tab_menu"].is_null()).await?;
    alice.sees_a_command_ended(3, "ran-in-home").await
}

async fn new_tab_without_agents_and_customise(alice: &Person, placed: &str) -> Result<()> {
    let (terminal, customise) = ("Terminal", "Customise quick actions…");
    let quiet = placed.replace("[surfaces]\n", "[surfaces]\nshow_detected_agents = false\n");
    alice.leaves_in_the_actions_file(&format!("{ACTIONS}{quiet}")).await?;
    alice.clicks("New tab").await?;
    let rows = [("Where am I", "1"), ("Ghost", "not installed"), ("My settings", "2"), (terminal, ""), (customise, "")];
    alice.sees_the_new_tab_menu(&rows, terminal).await?;
    alice.clicks(customise).await?;
    alice.sees_that("sees Settings on Quick actions", |s| s["settings"]["section"] == "quick-actions").await
}
