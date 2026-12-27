//! Helper shells shown in a pane's bar and thin read-only side panel:
//! each helper terminal started by a pane's program (`yori run`,
//! `Terminal::parent`), its pane bar button with a running count, and the
//! read-only log cache read through `yori_client::Client::read` without
//! attaching or taking control.

use super::layout::{PaneId, Rect};
use super::machines::MachineId;
use crate::language::messages::{panes, shells};
use crate::language::{Message, Said, Theirs};
use crate::model::machines::SessionView;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
use yori_client::orchestrate::ScreenText;
use yori_client::{Role, SessionId, Terminal, TerminalId, TerminalState};

/// How many lines of scrollback the read-only side panel requests.
pub const SHELL_HISTORY_LINES: u32 = 500;

/// How often an open read-only view refreshes a running helper's output.
pub const REFRESH_EVERY: Duration = Duration::from_millis(500);

/// Which parent terminal a shells panel belongs to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShellKey {
    /// The terminal's machine.
    pub machine: MachineId,
    /// The terminal's session.
    pub session: SessionId,
    /// The parent terminal whose helpers are listed.
    pub parent: TerminalId,
}

/// A pane bar's shell button: shown whenever the pane has helper terminals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    /// How many helpers are currently running.
    pub running: usize,
    /// All helpers (running and exited).
    pub total: usize,
    /// The shells side panel is open for this pane.
    pub pressed: bool,
}

/// Where the UI placed the shells side panel (`Geometry::shells`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelPlace {
    /// Beside the panes.
    Beside(Rect),
    /// The window is too narrow for the panel beside the panes.
    NoRoom,
}

/// What cleanup action, if any, this person can take on a helper shell now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellAction {
    /// Stop a running helper terminal.
    End,
    /// Remove an exited or lost helper terminal from the session.
    Remove,
}

/// Something clickable (or scrollable) for helper shells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// A pane bar's shells button.
    Button(PaneId),
    /// The scrollable list or log body.
    Body,
    /// The panel's title and the line under it, where they are cut short.
    Heading,
    /// Back from a single shell's log view to the shell list.
    Back,
    /// Open the viewed shell in a full interactive pane.
    Open,
    /// Close the side panel.
    Close,
    /// Pick a shell from the list by its index.
    Pick(usize),
    /// End a running helper shell from the list by its index.
    EndRow(usize),
    /// Remove an exited or lost helper shell from the list by its index.
    RemoveRow(usize),
    /// End the currently viewed running helper shell.
    EndViewed,
    /// Remove the currently viewed exited or lost helper shell.
    RemoveViewed,
    /// Remove every removable exited or lost helper shell of this parent.
    ClearExited,
}

/// What the open shells side panel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// The list of helper shells for this parent.
    List,
    /// Read-only log output for one helper terminal.
    Log(TerminalId),
}

/// One helper row shown in the side panel's list or log header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellItem {
    /// The helper's terminal id.
    pub terminal: TerminalId,
    /// Short display name for the helper.
    pub name: String,
    /// Secondary detail (command or foreground program), if distinct from `name`.
    pub subtitle: Option<String>,
    /// Whether the helper is currently running.
    pub running: bool,
    /// Its state in words (`running`, `exited`, `exited 1`, `lost`).
    pub state_label: Message,
    /// Cleanup action available for this helper, if any (`End` for running,
    /// `Remove` for exited/lost, `None` when unreachable, offline, or forbidden
    /// by this person's role).
    pub action: Option<ShellAction>,
}

/// The shells side panel open in a window.
#[derive(Debug, Clone, PartialEq)]
pub struct ShellPanel {
    /// Which parent terminal this panel belongs to.
    pub key: ShellKey,
    /// List of helpers, or one helper's read-only log.
    pub view: View,
    /// Scroll offset in logical pixels: in `Log`, distance scrolled up from
    /// the newest line (`0.0` sticks to the bottom); in `List`, distance
    /// scrolled down from the top.
    pub scroll: f32,
}

/// Cached read-only output for one helper terminal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellLog {
    /// Scrollback + visible lines, oldest first, with trailing empty screen
    /// lines trimmed.
    pub lines: Vec<String>,
    /// Why the last read failed, if it did.
    pub error: Option<Said>,
    /// Whether at least one read response has arrived.
    pub loaded: bool,
}

/// Per-workspace read-only log cache and refresh bookkeeping.
#[derive(Debug, Default)]
pub struct ShellsCache {
    logs: BTreeMap<(MachineId, TerminalId), ShellLog>,
    in_flight: BTreeSet<(MachineId, TerminalId)>,
    last_read: BTreeMap<(MachineId, TerminalId), Instant>,
}

impl ShellsCache {
    /// Cached log for `(machine, terminal)`, if any.
    pub fn get(&self, machine: &MachineId, terminal: &TerminalId) -> Option<&ShellLog> {
        self.logs.get(&(machine.clone(), terminal.clone()))
    }

    /// True if a read is already in flight for `(machine, terminal)`.
    pub fn is_in_flight(&self, machine: &MachineId, terminal: &TerminalId) -> bool {
        self.in_flight.contains(&(machine.clone(), terminal.clone()))
    }

    /// Marks a read in flight for `(machine, terminal)`.
    pub fn begin_read(&mut self, machine: MachineId, terminal: TerminalId, now: Instant) {
        let key = (machine, terminal);
        self.in_flight.insert(key.clone());
        self.last_read.insert(key, now);
    }

    /// When the next refresh is due for `(machine, terminal)`.
    pub fn next_due(&self, machine: &MachineId, terminal: &TerminalId) -> Option<Instant> {
        self.last_read.get(&(machine.clone(), terminal.clone())).map(|t| *t + REFRESH_EVERY)
    }

    /// Stores a completed read result and clears in-flight state.
    pub fn finish_read(
        &mut self,
        machine: MachineId,
        terminal: TerminalId,
        result: Result<ScreenText, Said>,
        now: Instant,
    ) {
        let key = (machine, terminal);
        self.in_flight.remove(&key);
        self.last_read.insert(key.clone(), now);
        let entry = self.logs.entry(key).or_default();
        entry.loaded = true;
        match result {
            Ok(screen) => {
                entry.lines = format_lines(&screen);
                entry.error = None;
            }
            Err(why) => entry.error = Some(why),
        }
    }
    /// Drops any cached log state for a removed helper terminal.
    pub fn remove(&mut self, machine: &MachineId, terminal: &TerminalId) {
        let key = (machine.clone(), terminal.clone());
        self.logs.remove(&key);
        self.in_flight.remove(&key);
        self.last_read.remove(&key);
    }
}

/// Direct helper terminals of `parent` inside `session`, running first.
pub fn helpers_in(session: &SessionView, parent: &TerminalId, role: Role, reachable: bool) -> Vec<ShellItem> {
    let mut items: Vec<ShellItem> = session
        .terminals
        .iter()
        .filter(|t| t.parent.as_ref() == Some(parent))
        .map(|t| item_from_terminal(t, role, reachable))
        .collect();
    items.sort_by_key(|item| !item.running);
    items
}

/// Whether `t` is a helper terminal whose parent is still listed and not lost
/// in `session`, so it can be reached from its parent's shells bar.
pub fn has_reachable_parent(session: &SessionView, t: &Terminal) -> bool {
    let Some(parent) = &t.parent else { return false };
    session.terminals.iter().any(|x| &x.id == parent && x.state != TerminalState::Lost)
}

fn item_from_terminal(t: &Terminal, role: Role, reachable: bool) -> ShellItem {
    let running = t.state == TerminalState::Running;
    let name = if !t.name.is_empty() {
        t.name.clone()
    } else if let Some(title) = t.title.as_deref().filter(|s| !s.is_empty()) {
        title.to_string()
    } else if !t.command.is_empty() {
        t.command.clone()
    } else {
        t.id.as_str().to_string()
    };
    let subtitle = t
        .program
        .as_ref()
        .map(|p| p.name.as_str())
        .or_else(|| (!t.command.is_empty()).then_some(t.command.as_str()))
        .filter(|s| *s != name)
        .map(str::to_string);
    let state_label = match t.state {
        TerminalState::Running => shells::running(),
        TerminalState::Exited { code: Some(0) | None, .. } => panes::exited(),
        TerminalState::Exited { code: Some(code), .. } => shells::exited_with(Theirs::number(code)),
        TerminalState::Unreachable => panes::unreachable(),
        TerminalState::Lost | TerminalState::LostKept => panes::lost(),
    };
    let action = action_for(t, role, reachable);
    ShellItem { terminal: t.id.clone(), name, subtitle, running, state_label, action }
}

fn action_for(t: &Terminal, role: Role, reachable: bool) -> Option<ShellAction> {
    if !reachable || !may_manage(role, t) {
        return None;
    }
    match t.state {
        TerminalState::Running => Some(ShellAction::End),
        TerminalState::Exited { .. } | TerminalState::Lost | TerminalState::LostKept => Some(ShellAction::Remove),
        TerminalState::Unreachable => None,
    }
}

fn may_manage(role: Role, t: &Terminal) -> bool {
    match role {
        Role::Owner => true,
        Role::Editor => t.started_by.as_ref().is_some_and(|p| p.is_you),
        Role::Viewer => false,
    }
}

/// Joins scrollback history and visible screen lines, trimming trailing empty
/// rows from the bottom of the terminal viewport.
pub fn format_lines(screen: &ScreenText) -> Vec<String> {
    let mut out: Vec<String> = screen.history.iter().chain(&screen.lines).cloned().collect();
    while out.last().is_some_and(|line| line.trim().is_empty()) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_client::{Size, Terminal};

    fn fake_terminal(id: &str, name: &str, parent: Option<&str>, state: TerminalState) -> Terminal {
        Terminal {
            id: TerminalId::new(id),
            session: SessionId::new("s1"),
            name: name.to_string(),
            folder: None,
            command: "zsh".to_string(),
            title: None,
            size: Size::new(80, 24),
            state,
            driver: None,
            watchers: Vec::new(),
            keep: false,
            program: None,
            started_by: None,
            agent: None,
            parent: parent.map(TerminalId::new),
            conversation: None,
            ports: Vec::new(),
            mic_ready: false,
        }
    }

    #[test]
    fn helpers_in_filters_by_parent_and_puts_running_first() {
        let session = SessionView {
            id: SessionId::new("s1"),
            name: "api".to_string(),
            terminals: vec![
                fake_terminal("p1", "agent", None, TerminalState::Running),
                fake_terminal("h1", "build", Some("p1"), TerminalState::Exited { code: Some(1), ended_by: None }),
                fake_terminal("h2", "server", Some("p1"), TerminalState::Running),
                fake_terminal("other", "tests", Some("p2"), TerminalState::Running),
            ],
            shared: false,
            structure: yori_client::Structure::default(),
            source: crate::model::machines::Source::Listed { role: yori_client::Role::Owner },
        };
        let items = helpers_in(&session, &TerminalId::new("p1"), Role::Owner, true);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "server");
        assert!(items[0].running);
        assert_eq!(items[0].action, Some(ShellAction::End));
        assert_eq!(items[1].name, "build");
        assert!(!items[1].running);
        assert_eq!(items[1].state_label.in_english(), "exited 1");
        assert_eq!(items[1].action, Some(ShellAction::Remove));

        let viewer = helpers_in(&session, &TerminalId::new("p1"), Role::Viewer, true);
        assert!(viewer.iter().all(|i| i.action.is_none()));
        let offline = helpers_in(&session, &TerminalId::new("p1"), Role::Owner, false);
        assert!(offline.iter().all(|i| i.action.is_none()));
    }

    #[test]
    fn format_lines_joins_history_and_trims_trailing_blanks() {
        let screen = ScreenText {
            history: vec!["line 1".into(), "line 2".into()],
            lines: vec!["line 3".into(), "".into(), "   ".into()],
            cursor: (0, 1),
            cols: 80,
            rows: 3,
            title: None,
            folder: None,
            alternate: false,
            agent: None,
        };
        assert_eq!(format_lines(&screen), vec!["line 1", "line 2", "line 3"]);
    }
}
