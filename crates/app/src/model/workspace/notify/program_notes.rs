//! The two notifications that come from a pane's own output: a title-read
//! agent's bell, and a program's own (`OSC 9`, `OSC 777`).

use super::super::Workspace;
use super::notifications::{Kind, PROGRAM_NOTE_EVERY};
use super::{Says, TerminalKey, line_and_machine};
use crate::language::Theirs;
use crate::language::messages::notifications;
use crate::model::agent_list::{self};

impl Workspace {
    /// Terminal `key`'s agent, known only from its title, now needs you by
    /// its bell (`bell.rs`, which checked it is out of view): its
    /// notification, if it notifies this person.
    pub(in super::super) fn notify_bell_ask(&mut self, key: &TerminalKey) {
        let listed = agent_list::listed(self);
        let Some(agent) = listed.iter().find(|a| a.machine == key.0 && a.terminal == key.1) else { return };
        if !self.notifies_of(agent, Kind::BellNeedsYou) {
            return;
        }
        let title = notifications::agent_needs_you(agent.name.clone(), Theirs::address(&agent.address));
        let says = Says { title: title.into(), lines: line_and_machine(agent) };
        self.show_note(key.clone(), Kind::BellNeedsYou, &says, None);
    }

    /// `pane`'s program asked for a notification in its live output (`OSC
    /// 9`, `OSC 777`; never a progress report, which `yori_vt` drops), at
    /// `now`: shown if its terminal notifies this person (the setting) and
    /// its tab isn't viewed, its text cleaned and bounded as a status
    /// report's is, at most one a terminal every [`PROGRAM_NOTE_EVERY`].
    pub(in super::super) fn on_program_note(
        &mut self,
        pane: crate::model::layout::PaneId,
        title: String,
        body: String,
        now: std::time::Instant,
    ) {
        let Some(p) = self.panes.get(&pane) else { return };
        let Some(terminal) = p.terminal.clone() else { return };
        let key = (p.machine.clone(), terminal);
        let address = p.address.clone().unwrap_or_else(|| key.1.as_str().to_string());
        let Some(t) = self.listed(&key.0, &key.1) else { return };
        if !self.notifies_terminal(t) || self.viewed_terminals().contains(&key) {
            return;
        }
        let title = yori_client::agent_text(&title, yori_client::MAX_AGENT_TITLE);
        let body = yori_client::agent_text(&body, yori_client::MAX_AGENT_MSG);
        if title.is_none() && body.is_none() {
            return;
        }
        if self.notifications.program_last.get(&key).is_some_and(|at| now.duration_since(*at) < PROGRAM_NOTE_EVERY) {
            return;
        }
        // An agent's own (its status, or its bell while it needs you) is
        // never displaced by it: that one's rules for going would be lost.
        if self.notifications.showing.get(&key).is_some_and(|n| n.kind != Kind::Program) {
            return;
        }
        self.notifications.program_last.insert(key.clone(), now);
        let machine = self.machines.get(&key.0).map(|m| m.name.clone()).unwrap_or_default();
        let (address, machine) = (Theirs::address(address), Theirs::name(machine));
        let (title, place) = match title {
            Some(title) => (Theirs::typed(title), notifications::terminal_on(address, machine)),
            None => (address, notifications::on(machine)),
        };
        let body = body.map(|body| Theirs::typed(body).into());
        let says = Says { title: title.into(), lines: body.into_iter().chain([place.into()]).collect() };
        self.show_note(key, Kind::Program, &says, None);
    }
}
