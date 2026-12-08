//! What each pane's attachment hears: attaching failing, the attachment's
//! events, an ending finished, and the window gaining focus.

use super::super::layout::PaneId;
use super::super::machines::{MachineId, Reach};
use super::super::pane::Status;
use super::Workspace;
use super::effect::Effect;
use yori_client::{Event, TerminalState};

impl Workspace {
    /// Attaching `pane` failed, and why.
    pub fn on_attach_failed(&mut self, pane: PaneId, why: String) {
        if let Some(p) = self.panes.get_mut(&pane)
            && !self.forgotten.contains_key(&p.machine)
        {
            p.status = Status::Failed(format!("couldn't attach: {why}"));
        }
    }

    /// `pane`'s attachment heard `event`.
    pub fn on_pane_event(&mut self, pane: PaneId, event: Event) {
        // A call refused while this pane's paste was going out: some of it
        // may be lost, so the rest isn't sent and the paste is ended.
        if matches!(event, Event::Error(_) | Event::InputRefused(_))
            && self.pasting.as_ref().is_some_and(|p| p.pane == pane)
        {
            self.cut_paste();
        }
        // Its machine was forgotten: it was let go, and keeps what it
        // showed then, whatever its attachment still said.
        if self.panes.get(&pane).is_some_and(|p| self.forgotten.contains_key(&p.machine)) {
            return;
        }
        // An ask of a pane not shown: the footer says so,
        // and its tab's label shows the asker.
        if let Event::ControlRequested(by) = &event
            && !self.is_shown(pane)
            && let Some(p) = self.panes.get(&pane)
        {
            let what = p.address.clone().unwrap_or_else(|| "a terminal".into());
            let who = if by.name.is_empty() { "someone" } else { by.name.as_str() };
            self.say_short(format!("{who} asks to drive {what}"), format!("{who} asks · {what}"));
        }
        let Some(p) = self.panes.get_mut(&pane) else { return };
        let driver_changed = matches!(event, Event::Driver(_) | Event::Lead(_) | Event::Redraw(_));
        // Every attach (and reattach) begins with a redraw.
        let attached = matches!(event, Event::Redraw(_));
        let agent_told = match &event {
            Event::Agent(status) => Some(status.live),
            _ => None,
        };
        let fed = match &event {
            Event::Redraw(bytes) | Event::Output(bytes) | Event::History(bytes) => bytes.len(),
            _ => 0,
        };
        p.apply(event);
        // Lost, but kept (the list said so first): it comes back.
        let machine = p.machine.clone();
        let kept = p.terminal.clone().and_then(|t| self.listed(&machine, &t).map(|x| x.state))
            == Some(TerminalState::LostKept);
        let Some(p) = self.panes.get_mut(&pane) else { return };
        if p.status == Status::Lost && kept {
            p.status = Status::LostKept;
        }
        self.send_replies(pane);
        // Its keys went nowhere, as the daemon said (a first key that lost
        // to someone else's, D26): said as any key typed
        // into a pane someone else drives.
        if self.panes.get_mut(&pane).is_some_and(|p| std::mem::take(&mut p.keys_went_nowhere)) {
            self.say_keys_go_nowhere(pane);
        }
        self.check_guesses(pane);
        let Some(p) = self.panes.get_mut(&pane) else { return };
        if fed > 0 {
            // Credit only once the bytes are in the pane's screen, so a pane
            // that can't keep up holds the daemon back.
            self.effects.push(Effect::Fed { pane, bytes: fed });
        }
        if driver_changed && p.is_driving() {
            // Its window's size now reaches the terminal.
            p.sent = None;
            self.relayout();
        }
        if attached {
            self.learn_home(pane);
            // A take or an ask the Agents view's button asked for.
            self.drive_when_attached(pane);
        }
        self.on_signals(pane);
        if let Some(live) = agent_told {
            self.on_agent_status(pane, live, std::time::Instant::now());
        }
        self.install_heard(pane);
        self.update_heard(pane);
        self.run_asks(pane);
    }

    /// What `pane`'s output just signalled: a bell; a title-read agent's
    /// spinner (working again), then a bell while not working (the pane
    /// keeps only a bell rung after its last spinner, so one piece of
    /// output ending "spinner, waiting, bell" needs you and one ending
    /// "bell, spinner" doesn't); then what the program asked to be told.
    fn on_signals(&mut self, pane: PaneId) {
        if self.panes.get_mut(&pane).is_some_and(|p| std::mem::take(&mut p.rang)) {
            self.on_bell(pane);
        }
        if self.panes.get_mut(&pane).is_some_and(|p| std::mem::take(&mut p.worked)) {
            self.on_worked(pane);
        }
        if self.panes.get_mut(&pane).is_some_and(|p| std::mem::take(&mut p.rang_idle)) {
            self.on_idle_bell(pane);
        }
        let notes = self.panes.get_mut(&pane).map(|p| std::mem::take(&mut p.notes)).unwrap_or_default();
        for (title, body) in notes {
            self.on_program_note(pane, title, body, std::time::Instant::now());
        }
    }

    /// Ending a terminal finished, or why it didn't.
    pub fn on_ended(&mut self, result: Result<(), String>) {
        if let Err(why) = result {
            self.say(format!("couldn't end the terminal: {why}"));
        }
    }

    /// The window gained focus: what changed elsewhere shows now.
    pub fn on_focus(&mut self) {
        self.effects.push(Effect::Refresh);
        self.files_on_focus();
        // An open Share dialog reads who has access again.
        self.share_focused_again();
        // Each shown pane's branch and diff are read again.
        self.bar_on_focus();
        // What's installed is looked at again after an hour.
        self.catalog_on_focus();
        // And each changes view shown.
        self.changes_on_focus();
        // And each worktrees tab shown, and each reached machine's
        // worktrees icon.
        self.worktrees_on_focus();
        // One of this home's that refused it is asked for again: it may
        // trust it now (paired again at the command line). Its client
        // dials it only if this home recorded it again since (a pairing),
        // else says at once what it was told, never dialing in vain. Not one
        // that only shared sessions: the access it removed stays removed.
        let refused: Vec<MachineId> = self
            .machines
            .list
            .iter()
            .filter(|m| matches!(m.reach, Reach::NotTrusted { .. }) && !m.is_shared() && self.kept.contains(&m.id))
            .map(|m| m.id.clone())
            .collect();
        if !refused.is_empty() {
            self.effects.push(Effect::Redial { machines: refused });
        }
    }
}
