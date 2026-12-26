//! Notifications: the OS's own message when an agent needs
//! you, or one of its turns ends into Finished, while its terminal's tab
//! isn't viewed here; withdrawn once that turn is seen on any of your
//! devices, its state moves on, its tab is viewed here or its terminal
//! goes. Which agents: the `notify` setting's (yours and those you drive,
//! every one, or none); under "mine" a helper's Finished is its parent's
//! to wait on, not yours to be told, while that parent runs, unless you
//! drive the helper.
//!
//! The facts are the daemon's, as each machine lists them (D27): each
//! terminal's own status record and turns, this person's seen turn, who
//! started it and who drives it. What is shown and when is decided here,
//! from changes of those listings, never from a timer or a poll; the
//! window shows them (`ui/notify.rs`), and a harness build counts them
//! (`state`'s `notifications`) and shows none.
//!
//! Two more come from a pane's own output, so from terminals this app has
//! a pane for, as the bell, under the same setting and only
//! out of view:
//!
//! - **A title-read agent's bell**: an agent known only from its title (a
//!   catalog agent that doesn't report) rang the bell while not working,
//!   so it needs you (`bell.rs`): "<agent> in api/1 needs you", over
//!   its title and "on studio"; withdrawn once its tab is viewed or its
//!   title shows a spinner again.
//! - **A program's own** (`OSC 9`, `OSC 777`, from any program; never a
//!   progress report, `OSC 9 ; 4`): its title (else its terminal's
//!   address) over its text, cleaned and bounded as a status report's
//!   text is; at most one a terminal every [`PROGRAM_NOTE_EVERY`](notifications::PROGRAM_NOTE_EVERY);
//!   withdrawn once its tab is viewed. No sound (only the bell sounds).

mod notifications;
mod program_notes;

use super::Workspace;
use crate::language::messages::notifications as messages;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::agent_list::{self, Listed};
use crate::model::machines::MachineId;
use crate::model::settings::Notify;
pub(super) use notifications::Says;
use notifications::Subject;
pub use notifications::{About, Kind, Note, Notifications, Op};
use std::collections::BTreeSet;
use yori_client::agents::State;
use yori_client::{AgentState, Terminal, TerminalId, TerminalState};

/// A terminal, wherever its panes are.
type TerminalKey = (MachineId, TerminalId);

/// An agent's own record as a listing has it: its state, its turns and
/// this person's seen turn.
type Record = (AgentState, u64, u64);

/// What a listing's change of an agent's own record calls for, the
/// same changes the agent sounds play for (`Heard::of`): its state
/// becoming blocked or failed, or a turn ending into done or idle that
/// this person hasn't seen. A listing can hold several changes at once
/// (at most ten a second reach it), so needing you again with a turn
/// ended since (blocked, working, blocked) is a new ask too.
fn called_for(before: (AgentState, u64), now: (AgentState, u64), seen: u64) -> Option<Kind> {
    let needs_you = |s: AgentState| matches!(s, AgentState::Blocked | AgentState::Error);
    if needs_you(now.0) && (!needs_you(before.0) || now.1 > before.1) {
        return Some(Kind::NeedsYou);
    }
    let ended = now.1 > before.1 && matches!(now.0, AgentState::Done | AgentState::Idle);
    (ended && now.1 > seen).then_some(Kind::Finished)
}

/// What an agent's own record `now` calls for ([`called_for`]) after what
/// was last heard of it, `before`: nothing for a machine never heard
/// before (`machine_heard` false: the app launching or reaching it); an
/// agent new to a machine heard before is compared as idle at its turn.
/// Notifications and agent sounds each keep what they last heard, and
/// both decide by this.
pub(in crate::model::workspace) fn called_for_since(
    before: Option<(AgentState, u64)>,
    machine_heard: bool,
    now: (AgentState, u64),
    seen: u64,
) -> Option<Kind> {
    before.or(machine_heard.then_some((AgentState::Idle, now.1))).and_then(|b| called_for(b, now, seen))
}

/// Under "mine", a helper's Finished is its parent's to wait on, not this
/// person's to be told or hear, while that parent runs, unless they drive
/// the helper; its Needs you is
/// theirs.
fn parents_to_wait_on(setting: Notify, kind: Kind, parent_runs: bool, driven: bool) -> bool {
    setting == Notify::Mine && kind == Kind::Finished && parent_runs && !driven
}

/// Under a notification of `agent`'s: its line, then where it runs.
fn line_and_machine(agent: &Listed) -> Vec<Said> {
    vec![agent.line.clone(), messages::on(Theirs::name(&agent.machine_name)).into()]
}

/// This app's person drives `agent`'s terminal.
fn drives(agent: &Listed) -> bool {
    agent.driver.as_ref().is_some_and(|d| d.is_you)
}

impl Workspace {
    /// The `notify` setting: what is shown now and isn't for the new
    /// choice goes.
    pub fn set_notify(&mut self, setting: Notify) {
        self.notifications.setting = setting;
        let keys: Vec<(TerminalKey, Kind)> =
            self.notifications.showing.iter().map(|(k, n)| (k.clone(), n.kind)).collect();
        let listed = agent_list::listed(self);
        for (key, kind) in keys {
            let still = match kind {
                Kind::Program => self.listed(&key.0, &key.1).is_some_and(|t| self.notifies_terminal(t)),
                _ => listed
                    .iter()
                    .find(|a| a.machine == key.0 && a.terminal == key.1)
                    .is_some_and(|a| self.notifies_of(a, kind)),
            };
            if !still {
                self.notifications.withdraw(&key);
            }
        }
    }

    /// Whether `agent` notifies this person, by the setting: theirs
    /// (their person started it) or one they drive, for "mine".
    fn notifies(&self, agent: &Listed) -> bool {
        match self.notifications.setting {
            Notify::Off => false,
            Notify::All => true,
            Notify::Mine => agent.mine() || drives(agent),
        }
    }

    /// Whether terminal `t`'s program notifies this person of what it asks
    /// for itself (`OSC 9`, `OSC 777`), by the setting: under "mine", a
    /// terminal their person started or they drive.
    fn notifies_terminal(&self, t: &yori_client::Terminal) -> bool {
        match self.notifications.setting {
            Notify::Off => false,
            Notify::All => true,
            Notify::Mine => {
                t.started_by.as_ref().is_some_and(|p| p.is_you) || t.driver.as_ref().is_some_and(|d| d.is_you)
            }
        }
    }

    /// Whether `agent` notifies this person of `kind`: as
    /// [`Workspace::notifies`], but under "mine" a helper's Finished
    /// doesn't while its parent runs, since its parent waits on it, unless this
    /// person drives the helper; its Needs you does. Once the parent has ended
    /// or been removed (an `--outlive` helper carries on), its Finished is this
    /// person's to be told, as any agent's of theirs.
    fn notifies_of(&self, agent: &Listed, kind: Kind) -> bool {
        let waits = parents_to_wait_on(self.notifications.setting, kind, agent.parent_runs, drives(agent));
        self.notifies(agent) && !waits
    }

    /// Whether terminal `t` of session `s` on `machine` sounds for this
    /// person when its agent's `kind` is heard: the agents the `notify` setting
    /// covers, pane or not, as [`Workspace::notifies_of`] has them, except that
    /// a helper with a pane here sounds when it finishes too. Read from what is
    /// listed of the terminal, never its agent record, which can reach the app
    /// after a pane's first status.
    pub(super) fn sounds_of(
        &self,
        machine: &MachineId,
        s: &crate::model::machines::SessionView,
        t: &Terminal,
        kind: Kind,
    ) -> bool {
        let driven = t.driver.as_ref().is_some_and(|d| d.is_you);
        let waits = parents_to_wait_on(self.notifications.setting, kind, agent_list::parent_runs(s, t), driven);
        let shown = self.panes.values().any(|p| &p.machine == machine && p.terminal.as_ref() == Some(&t.id));
        self.notifies_terminal(t) && (!waits || shown)
    }

    /// The terminals of the tab viewed now (selected, the window focused
    /// and shown): seen here.
    pub(super) fn viewed_terminals(&self) -> BTreeSet<TerminalKey> {
        self.viewed_tabs()
            .into_iter()
            .filter_map(|t| self.layout.tab(t))
            .flat_map(|t| t.root.panes())
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|p| self.panes.get(p))
            .filter_map(|p| Some((p.machine.clone(), p.terminal.clone()?)))
            .collect()
    }

    /// `machine` listed its sessions again: each agent there whose own
    /// record changed so that it calls for a notification has one, if it
    /// notifies this person and its tab isn't viewed; those shown that no
    /// longer hold go.
    pub(super) fn notify_listed(&mut self, machine: &MachineId) {
        let Some(m) = self.machines.get(machine) else { return };
        // Listed before: an agent new to this listing is new now.
        let known = self.notifications.listed.contains(machine);
        let mut called = Vec::new();
        let mut listed_here = BTreeSet::new();
        // Each running terminal's own record: its state, turns and this
        // person's seen turn.
        let mut records: Vec<(TerminalId, Option<Record>)> = Vec::new();
        for t in m.sessions.iter().flat_map(|s| &s.terminals) {
            listed_here.insert(t.id.clone());
            if t.state == TerminalState::Running {
                records.push((t.id.clone(), t.agent.as_ref().map(|a| (a.state, a.turn, a.seen))));
            }
        }
        for (terminal, record) in records {
            let key = (machine.clone(), terminal);
            match record {
                Some((state, turn, seen)) => {
                    let before = self.notifications.heard.insert(key.clone(), (state, turn));
                    if let Some(kind) = called_for_since(before, known, (state, turn), seen) {
                        called.push((key, kind, (turn > seen).then_some(turn)));
                    }
                }
                None => {
                    self.notifications.heard.remove(&key);
                }
            }
        }
        self.notifications.heard.retain(|(mm, t), _| mm != machine || listed_here.contains(t));
        self.notifications.program_last.retain(|(mm, t), _| mm != machine || listed_here.contains(t));
        self.notifications.listed.insert(machine.clone());
        let viewed = self.viewed_terminals();
        let listed = if called.is_empty() { Vec::new() } else { agent_list::listed(self) };
        let called: Vec<(TerminalKey, Kind, Option<u64>, &Listed)> = called
            .into_iter()
            .filter_map(|(key, kind, turn)| {
                let agent = listed.iter().find(|a| a.machine == key.0 && a.terminal == key.1)?;
                (!viewed.contains(&key) && self.notifies_of(agent, kind)).then_some((key, kind, turn, agent))
            })
            .collect();
        // What no longer holds goes; one a newer replaces is replaced.
        let replaced: BTreeSet<TerminalKey> = called.iter().map(|(key, ..)| key.clone()).collect();
        self.withdraw_settled_but(Some(machine), &replaced);
        let shown: Vec<(TerminalKey, Kind, Option<u64>, Says)> = called
            .into_iter()
            .map(|(key, kind, turn, agent)| {
                let terminal = Theirs::address(&agent.address);
                let title = match kind {
                    Kind::Finished => messages::finished(terminal),
                    _ => messages::needs_you(terminal),
                };
                (key, kind, turn, Says { title: title.into(), lines: line_and_machine(agent) })
            })
            .collect();
        for (key, kind, turn, says) in shown {
            self.show_note(key, kind, &says, turn);
        }
    }

    /// Show a notification for terminal `key`, in place of the one shown
    /// for it, if any.
    fn show_note(&mut self, key: TerminalKey, kind: Kind, says: &Says, turn: Option<u64>) {
        let of = Subject { machine: key.0.clone(), about: About::Terminal(key.1.clone()), kind };
        let note = Note { turn, ..self.notifications.note(of, says, &self.languages) };
        let replaces = self.notifications.showing.insert(key, note.clone()).map(|old| old.id);
        self.notifications.shown += 1;
        self.notifications.last = Some(note.clone());
        self.notifications.pending.push(Op::Show { note, replaces });
    }

    /// Withdraw each notification (on `machine`, or anywhere) that no
    /// longer holds: its terminal gone or ended, its state moved on,
    /// the turn it was for seen on any device, its tab viewed here, or it
    /// no longer notifies this person (someone else took the drive of
    /// another's agent). An unreachable terminal keeps it: its machine
    /// doesn't know that anything moved on.
    pub(super) fn withdraw_settled(&mut self, machine: Option<&MachineId>) {
        self.withdraw_settled_but(machine, &BTreeSet::new());
    }

    /// [`Workspace::withdraw_settled`], but for the terminals in `kept`,
    /// whose notification a newer one is about to replace.
    fn withdraw_settled_but(&mut self, machine: Option<&MachineId>, kept: &BTreeSet<TerminalKey>) {
        if self.notifications.showing.is_empty() {
            return;
        }
        let viewed = self.viewed_terminals();
        let listed = agent_list::listed(self);
        let settled: Vec<TerminalKey> = self
            .notifications
            .showing
            .iter()
            .filter(|(key, _)| !kept.contains(*key))
            .filter(|((m, _), _)| machine.is_none_or(|mm| mm == m))
            .filter(|(key, note)| {
                if viewed.contains(*key) {
                    return true;
                }
                let Some(t) = self.listed(&key.0, &key.1) else { return true };
                // A program's own: until viewed, or its terminal removed.
                if note.kind == Kind::Program {
                    return !self.notifies_terminal(t);
                }
                if t.state == TerminalState::Unreachable {
                    return false;
                }
                let agent = listed.iter().find(|a| a.machine == key.0 && a.terminal == key.1);
                if !agent.is_some_and(|a| self.notifies_of(a, note.kind)) {
                    return true;
                }
                // A title-read agent's bell: until it no longer needs you.
                if note.kind == Kind::BellNeedsYou {
                    return self.bell_ask(&key.0, &key.1).is_none();
                }
                let Some(state) = State::of_terminal(t) else { return true };
                let seen = t.agent.as_ref().map_or(0, |a| a.seen);
                match note.kind {
                    Kind::NeedsYou => state != State::NeedsYou || note.turn.is_some_and(|turn| seen >= turn),
                    Kind::Finished => state != State::Finished,
                    // Settled above; a chat's are never among these.
                    Kind::BellNeedsYou | Kind::Program | Kind::Chat => true,
                }
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in settled {
            self.notifications.withdraw(&key);
        }
    }

    /// The person clicked notification `id`: its agent's pane,
    /// focused, its tab opened where this window has none; a terminal no
    /// longer listed opens the Agents view. The window comes forward (the
    /// window's to do). The OS took it away itself.
    pub fn notification_clicked(&mut self, id: u64) -> Result<(), Said> {
        if let Some(key) = self.notifications.chats.iter().find(|(_, n)| n.id == id).map(|(k, _)| k.clone()) {
            self.notifications.chats.remove(&key);
            self.notifications.clicked += 1;
            return self.chat_go(&key.0, &key.1);
        }
        let shown = self.notifications.showing.iter().find(|(_, n)| n.id == id).map(|(k, _)| k.clone());
        // One withdrawn as it was clicked: the click still goes.
        let Some(key) = shown.clone().or_else(|| self.notifications.recent.remove(&id)) else {
            return Err(refusals::no_notification(Theirs::number(id)).into());
        };
        if shown.is_some() {
            self.notifications.showing.remove(&key);
        }
        self.notifications.clicked += 1;
        let listed = agent_list::listed(self);
        match listed.iter().find(|a| a.machine == key.0 && a.terminal == key.1) {
            Some(agent) => {
                let session = agent.session.clone();
                self.agents_view_go(&key.0, &session, &key.1, false)
            }
            None => {
                // A program's own, in a terminal that isn't an agent: its pane.
                let session = self.machines.get(&key.0).and_then(|m| {
                    m.sessions.iter().find(|s| s.terminals.iter().any(|t| t.id == key.1)).map(|s| s.id.clone())
                });
                match session {
                    Some(session) => self.open_terminal(key.0.as_str(), session.as_str(), key.1.as_str()),
                    None => {
                        self.open_agents_view();
                        Ok(())
                    }
                }
            }
        }
    }

    /// Notification `id` went without this app (the person closed it, or
    /// the notification server let it expire): nothing to withdraw.
    pub fn notification_gone(&mut self, id: u64) {
        self.notifications.showing.retain(|_, n| n.id != id);
        self.notifications.chats.retain(|_, n| n.id != id);
        self.notifications.recent.remove(&id);
    }

    /// The desktop gave notification `id` its own id (`state` says it).
    pub fn notification_shown_as(&mut self, id: u64, desktop: String) {
        let mut shown = self.notifications.showing.values_mut().chain(self.notifications.chats.values_mut());
        if let Some(note) = shown.find(|n| n.id == id) {
            note.desktop = Some(desktop);
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
