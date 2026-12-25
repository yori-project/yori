//! Every word Yori says comes from a language pack.

use crate::prelude::*;

/// S-197: every view, menu, dialog and notification opened with the test pack shows no text outside a pack, and none cut off without a tooltip.
// Alice's laptop runs her shell and the stand-in agent, and Ben has shared a
// shell of studio's with her, which he drives. Her Yori is in the language
// made for tests, whose every word is marked. She opens each view, menu and
// dialog in turn and asks Ben to drive: she sees marked words and names,
// nothing else, and none of Yori's cut short with nothing that says the rest.
// Then she turns to another app, the agent needs her, and the notification's
// words are marked too.
#[scenario(id = "S-197", tags = ["app", "network"])]
async fn every_word_yori_says_is_from_a_language_pack(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let theirs = shared_by_ben(w, &laptop).await?;
    let ann = w.person("ann").owner_on(&laptop).await?;
    let shell = ann.start(&laptop, "api", Program::Shell).await?;
    let agent = starts_an_agent(&ann, &laptop).await?;
    let alice = opens_yori_in_the_test_language(w, &laptop).await?;
    asks_to_drive(&alice, &theirs).await?;
    each_menu_and_dialog(&alice, &shell).await?;
    each_view(&alice, &shell).await?;
    is_notified(&alice, &ann, &agent).await
}

async fn opens_yori_in_the_test_language(w: &mut World, laptop: &Machine) -> Result<Person> {
    let alice = w.person("alice").on(laptop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    alice.sets_setting("language", "qps-Ploc").await?;
    alice.focuses_window(true).await?;
    Ok(alice)
}

/// Another app is in front when `agent`, whose pane is open, asks for her.
async fn is_notified(alice: &Person, ann: &Person, agent: &Terminal) -> Result<()> {
    alice.opens_session(agent).await?;
    alice.focuses_window(false).await?;
    ann.types(agent, "report state=blocked:kind=permission\r").await?;
    alice.sees_that("is notified in the language", notified_in_the_language).await
}

/// Ben's shell on studio, which he shared with the person at `laptop` and
/// drives.
async fn shared_by_ben(w: &mut World, laptop: &Machine) -> Result<Terminal> {
    let studio = w.machine("studio").await?;
    let ben = w.person("ben").owner_on(&studio).await?;
    let shell = ben.start(&studio, "pair", Program::Shell).await?;
    ben.attach(&shell).await?;
    ben.types(&shell, "echo ready\r").await?;
    let invite = ben.invites(&shell, Role::Editor).await?;
    let at_laptop = w.person("laptop").cli().on(laptop).joins_with(&invite, &shell).await?;
    at_laptop.detach(&shell).await?;
    Ok(shell)
}

async fn starts_an_agent(ann: &Person, laptop: &Machine) -> Result<Terminal> {
    let agent = ann.start(laptop, "agent", Program::ReportingAgent).await?;
    ann.attach(&agent).await?;
    ann.sees(&agent, "fake agent status: answered").await?;
    Ok(agent)
}

async fn asks_to_drive(alice: &Person, theirs: &Terminal) -> Result<()> {
    alice.opens_session(theirs).await?;
    alice.does("drive.ask", &[]).await?;
    alice.sees_only_pack_words("the pane once asked for", "panes.asked").await
}

/// What stays open once opened, from the pane of `shell`.
async fn each_view(alice: &Person, shell: &Terminal) -> Result<()> {
    for (view, command, message) in VIEWS {
        alice.goes_to_the_pane_of(shell).await?;
        alice.does(command, &[]).await?;
        alice.sees_only_pack_words(view, message).await?;
    }
    Ok(())
}

/// What opens over the pane of `shell`.
async fn each_menu_and_dialog(alice: &Person, shell: &Terminal) -> Result<()> {
    alice.opens_session(shell).await?;
    alice.right_clicks_the_pane_of(shell, false).await?;
    alice.sees_only_pack_words("the pane's menu", "commands.split_right").await?;
    alice.presses("Escape").await?;
    for (view, command, message) in OVER_THE_PANES {
        alice.does(command, &[]).await?;
        alice.sees_only_pack_words(view, message).await?;
        alice.presses("Escape").await?;
    }
    Ok(())
}

/// Whether a notification shows whose every line is marked, but for the
/// agent's own name.
fn notified_in_the_language(s: &serde_json::Value) -> bool {
    let note = &s["notifications"]["showing"][0];
    let said = |part: &str| note[part].as_str().unwrap_or_default().to_string();
    let marked = |line: &str| line.starts_with('⟦') && line.ends_with('⟧');
    marked(&said("title")) && said("body").lines().all(|line| marked(line) || line == "yori-fake-agent")
}

/// What closes with Escape: its name, the command that opens it and a
/// message only it has.
const OVER_THE_PANES: &[(&str, &str, &str)] = &[
    ("the new tab menu", "tab.new-menu", "sidebar.new_tab_on"),
    ("the terminal's find", "terminal.find", "commands.terminal_find"),
    ("Jump anywhere", "jump", "jump."),
    ("the Share dialog", "session.share", "sharing."),
    ("the question before a terminal ends", "terminal.end", "ending."),
    ("adding a machine", "machine.connect", "connect."),
    ("pairing", "pairing.open", "connect."),
];

/// What stays open: a tab's, or beside or over the panes.
const VIEWS: &[(&str, &str, &str)] = &[
    ("the session's history", "session.history", "history."),
    ("the changes", "changes.open", "changes."),
    ("the worktrees", "worktrees.open", "worktrees."),
    ("the Agents view", "agents.view", "agents."),
    ("the extensions", "extensions.open", "extensions."),
    ("the settings", "settings.open", "settings."),
    ("the settings' machines", "settings.machines", "machines."),
    ("the chat", "chat.toggle", "chat."),
    ("the quick start guide", "quick-start.open", "quick_start."),
];
