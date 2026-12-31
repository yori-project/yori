//! Tests of the commands: their ids and which repeat.

use super::*;
use crate::model::git_commands::GitCommand;

#[test]
fn every_id_reads_back_and_is_unique() {
    let all = Command::all();
    for c in &all {
        assert_eq!(Command::from_id(&c.id()), Some(*c), "{}", c.id());
    }
    let mut ids: Vec<String> = all.iter().map(|c| c.id()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all.len());
    assert_eq!(Command::from_id("pane.split"), None);
}

#[test]
fn a_held_paste_key_pastes_once() {
    assert!(!Command::Paste.repeats() && !Command::SendText.repeats());
    assert!(Command::NextPane.repeats() && Command::Copy.repeats() && Command::LineStart.repeats());
}

/// Every command's id and title before the git menu's, in Jump anywhere's
/// order: `keys.toml` files and the automation socket name these ids, so
/// none may change.
const BEFORE_GIT_MENU: &[(&str, &str)] = &[
    ("jump", "Jump anywhere"),
    ("tab.new", "New tab"),
    ("tab.new-browser", "New browser tab"),
    ("tab.new-menu", "New tab: a terminal or an agent"),
    ("session.new", "New session"),
    ("window.new", "New window"),
    ("window.close", "Close window"),
    ("window.minimize", "Minimize window"),
    ("window.maximize", "Maximize or restore window"),
    ("window.next", "Next window"),
    ("window.previous", "Previous window"),
    ("window.focus", "Go to window"),
    ("tab.to-new-window", "Move tab to new window"),
    ("tab.to-window", "Move tab to window"),
    ("pane.split-right", "Split right"),
    ("pane.split-down", "Split down"),
    ("pane.next", "Next pane"),
    ("pane.previous", "Previous pane"),
    ("pane.close", "Close pane"),
    ("pane.zoom", "Zoom pane"),
    ("pane.to-tab", "Move pane to a new tab"),
    ("pane.to-private", "Move pane to a private session"),
    ("terminal.end", "End terminal"),
    ("terminal.keep", "Keep terminal"),
    ("terminal.fork-conversation", "Fork conversation"),
    ("drive.take-or-hand-back", "Drive: take, ask, or hand back"),
    ("drive.ask", "Ask to drive"),
    ("drive.hand-over", "Hand over to the asker"),
    ("drive.not-now", "Not now: turn down an ask"),
    ("session.share", "Share session"),
    ("session.history", "Session history"),
    ("chat.toggle", "Chat"),
    ("chat.expand", "Expand chat"),
    ("chat.collapse", "Collapse chat"),
    ("tab.next", "Next tab"),
    ("tab.previous", "Previous tab"),
    ("tab.next-session", "Next session's tabs"),
    ("tab.previous-session", "Previous session's tabs"),
    ("tab.select-1", "Show tab 1"),
    ("tab.select-2", "Show tab 2"),
    ("tab.select-3", "Show tab 3"),
    ("tab.select-4", "Show tab 4"),
    ("tab.select-5", "Show tab 5"),
    ("tab.select-6", "Show tab 6"),
    ("tab.select-7", "Show tab 7"),
    ("tab.select-8", "Show tab 8"),
    ("tab.select-9", "Show tab 9"),
    ("edit.copy", "Copy"),
    ("edit.paste", "Paste"),
    ("edit.select-all", "Select all"),
    ("echo.selection", "Echo the selection"),
    ("mic.toggle", "Toggle microphone pass-through"),
    ("input.line-start", "Go to start of line"),
    ("input.line-end", "Go to end of line"),
    ("input.delete-to-line-start", "Delete to start of line"),
    ("input.send", "Send text"),
    ("scroll.previous-prompt", "Scroll to the previous prompt"),
    ("scroll.next-prompt", "Scroll to the next prompt"),
    ("scroll.page-up", "Scroll up a page"),
    ("scroll.page-down", "Scroll down a page"),
    ("scroll.line-up", "Scroll up a line"),
    ("scroll.line-down", "Scroll down a line"),
    ("scroll.top", "Scroll to top"),
    ("scroll.bottom", "Scroll to bottom"),
    ("sidebar.toggle", "Collapse or expand the sidebar"),
    ("machine.star", "Star a machine"),
    ("machine.collapse", "Collapse or expand a machine"),
    ("machine.set-ssh", "SSH address for a machine"),
    ("machine.remove", "Remove a machine"),
    ("machine.rename", "Rename a machine"),
    ("machine.update", "Update a machine"),
    ("machine.update-all", "Update this machine and every server"),
    ("machine.match", "Update a machine to match this one"),
    ("session.leave", "Leave a shared session"),
    ("machine.connect", "Add a machine"),
    ("pairing.open", "Let another device add this one"),
    ("connect.pair", "Add a machine nearby"),
    ("connect.answer", "Answer the pairing's code"),
    ("connect.look-again", "Look again for machines nearby"),
    ("connect.install", "Install and connect a server"),
    ("connect.go-on", "Answer an install's go-ahead"),
    ("connect.linger", "Answer whether its terminals keep running"),
    ("connect.add-key", "Add a machine by its key"),
    ("settings.open", "Settings"),
    ("settings.machines", "Settings: Machines"),
    ("agents.view", "Agents view"),
    ("theme.switch", "Switch theme"),
    ("stack.turn", "Show a block in a stack"),
    ("layout.switch", "Switch layout"),
    ("block.hide", "Hide block"),
    ("block.show", "Show block"),
    ("layout.reset", "Reset layout"),
    ("layout.save-as", "Save as layout…"),
    ("layout.duplicate", "Duplicate layout…"),
    ("block.choose-terminal", "Choose a terminal"),
    ("block.show-nothing", "Show nothing here"),
    ("block.open-in-panes", "Open in the panes"),
    ("language.edit", "Edit language file"),
    ("session.open", "Open session"),
    ("agent.start", "Start an agent"),
    ("agent.favourite", "Favourite agent"),
    ("machine.folders", "Show or hide a machine's folders"),
    ("folder.toggle", "Expand or collapse a folder"),
    ("folder.hidden", "Show or hide hidden files"),
    ("folder.refresh", "Refresh folders"),
    ("file.open", "Open file"),
    ("file.copy-path", "Copy path"),
    ("folder.new-terminal", "New terminal tab in a folder"),
    ("pin.add", "Pin a folder"),
    ("pin.remove", "Unpin"),
    ("pin.open", "New terminal tab in a pin"),
    ("pin.files", "Show or hide a pin's files"),
    ("pin.group", "Group a pin with another"),
    ("pin.ungroup", "Take a pin out of its group"),
    ("pin.rename-group", "Rename a group"),
    ("viewer.find", "Find in file"),
    ("viewer.find-next", "Find next"),
    ("viewer.reload", "Reload file"),
    ("viewer.save", "Save file"),
    ("viewer.overwrite", "Overwrite file on disk"),
    ("viewer.toggle-preview", "Toggle preview / source"),
    ("terminal.find", "Find in terminal"),
    ("terminal.find-next", "Find next in terminal"),
    ("terminal.find-previous", "Find previous in terminal"),
    ("changes.open", "Show changes"),
    ("git.switch-branch", "Switch branch"),
    ("git.create-branch", "Create branch"),
    ("changes.stage-hunk", "Stage hunk"),
    ("changes.unstage-hunk", "Unstage hunk"),
    ("changes.stage-file", "Stage file"),
    ("changes.unstage-file", "Unstage file"),
    ("changes.stage-all", "Stage all"),
    ("changes.unstage-all", "Unstage all"),
    ("changes.discard-file", "Discard a file's changes"),
    ("changes.discard-hunk", "Discard hunk"),
    ("changes.commit", "Commit staged files"),
    ("changes.next-file", "Next changed file"),
    ("changes.previous-file", "Previous changed file"),
    ("changes.next-hunk", "Next hunk"),
    ("changes.previous-hunk", "Previous hunk"),
    ("changes.layout", "Show the diff unified or side by side"),
    ("changes.compare", "Show uncommitted or branch changes"),
];

/// Every command's id and title after the git menu's.
const AFTER_GIT_MENU: &[(&str, &str)] = &[
    ("worktrees.open", "Show worktrees"),
    ("worktrees.clean-up", "Clean up worktree"),
    ("forward.open", "Forward a port of a machine"),
    ("forward.stop", "Stop forwarding a port"),
    ("snippet.run", "Run a snippet"),
    ("snippet.create", "Create snippet"),
    ("quick_action.run", "Run a quick action"),
    ("quick_action.add-icon", "Add quick action icon"),
    ("quick-start.open", "Quick start"),
    ("setup.open", "Set up your machines"),
];
const PANEL_COMMANDS: &[(&str, &str)] = &[("extensions.open", "Extensions")];

#[test]
fn every_command_keeps_its_id_title_and_place() {
    let named = |(id, title): &(&str, &str)| (id.to_string(), title.to_string());
    let menu = GitCommand::ALL.map(|g| (g.id().to_string(), g.title().in_english()));
    let mut expected: Vec<(String, String)> =
        BEFORE_GIT_MENU.iter().map(named).chain(menu).chain(AFTER_GIT_MENU.iter().map(named)).collect();
    if crate::panel::SUPPORTED {
        expected.extend(PANEL_COMMANDS.iter().map(named));
    }
    let all: Vec<(String, String)> = Command::all().into_iter().map(|c| (c.id(), c.title().in_english())).collect();
    assert_eq!(all, expected);
}
