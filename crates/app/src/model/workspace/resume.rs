//! The window's side of a history tab's **Resume** buttons (the button itself
//! is `model::resume`): which entries offer one, from what the machine's
//! listing says runs there (D27), and what a click starts: the agent's resume
//! form, through its machine's login shell, in the folder its start recorded,
//! in a new tab of that session while the session runs, else in a new session
//! there. The machine decides whether it may start; a refusal shows in the
//! history tab.

use super::super::catalog::conversation::{self, Form};
use super::super::history::Line;
use super::super::layout::PaneId;
use super::super::machines::{MachineId, Place};
use super::super::resume::{Resume, resumable};
use super::super::run::Run;
use super::Workspace;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use yori_client::Happened;

/// What Resume on an entry offers.
enum Offer {
    /// A click runs `run`: the agent `program`'s resume form.
    Runs { program: String, run: Run },
    /// It can't run there now, and why.
    Dimmed { program: String, why: Said },
}

impl Workspace {
    /// The entries of the history tab in `pane` as drawn, each with its
    /// Resume button, if it has one: busy while a Resume from the tab is
    /// starting.
    pub fn history_lines(&self, pane: PaneId) -> Vec<Line> {
        let Some(view) = self.history.get(&pane) else { return Vec::new() };
        let starting = self.resume_starting(pane);
        let mut lines = view.lines();
        for line in &mut lines {
            line.resume = self.resume_offer(&view.machine, &line.entry.what).map(|offer| match offer {
                Offer::Runs { program, .. } if starting => Resume::Starting { program },
                Offer::Runs { program, .. } => Resume::Ready { program },
                Offer::Dimmed { program, why } => Resume::Dimmed { program, why },
            });
        }
        lines
    }

    /// Resume, clicked on entry `number` of the history tab in `pane`.
    /// Refused, saying why, where the entry offers none or it is dimmed,
    /// and while a Resume from the tab is starting: one at a time.
    pub fn history_resume(&mut self, pane: PaneId, number: u64) -> Result<(), Said> {
        if self.resume_starting(pane) {
            return Err(refusals::resume_starting().into());
        }
        let view = self.history.get(&pane).ok_or_else(refusals::history_closed)?;
        let (machine, session) = (view.machine.clone(), view.session.clone());
        let what = view.entry(number).map(|e| e.what.clone()).ok_or_else(refusals::entry_gone)?;
        let (_, folder) = resumable(&what).ok_or_else(refusals::nothing_to_resume)?;
        let folder = Some(folder.clone());
        let run = match self.resume_offer(&machine, &what) {
            Some(Offer::Runs { run, .. }) => run,
            Some(Offer::Dimmed { why, .. }) => return Err(why),
            None => return Err(refusals::conversation_runs().into()),
        };
        let runs = self.machines.get(&machine).is_some_and(|m| m.sessions.iter().any(|s| s.id == session));
        let started = if runs {
            self.new_tab_in(Place::new(machine, session), folder, run)?
        } else {
            self.start_session(machine, folder, run, true)?
        };
        self.resumes.insert(started, pane);
        if let Some(v) = self.history.get_mut(&pane) {
            v.refused = None;
        }
        Ok(())
    }

    /// A Resume from the history tab in `pane` waits for its machine's
    /// answer: its tab is still there, and its start hasn't been answered.
    fn resume_starting(&self, pane: PaneId) -> bool {
        self.resumes.iter().any(|(started, from)| *from == pane && self.panes.contains_key(started))
    }

    /// The terminal a Resume started for `pane` did start: nothing more
    /// waits on it.
    pub(super) fn resume_started(&mut self, pane: PaneId) {
        self.resumes.remove(&pane);
    }

    /// The terminal started for `pane` was refused, saying `why`: if a
    /// Resume started it, its tab goes and the history tab it came from
    /// says why, focused.
    pub(super) fn resume_refused(&mut self, pane: PaneId, why: Said) {
        let Some(history) = self.resumes.remove(&pane) else { return };
        let _ = self.close_pane(pane);
        if let Some(v) = self.history.get_mut(&history) {
            v.refused = Some(why);
            self.layout.focus(history);
            self.relayout();
        }
    }

    /// What Resume on the entry `what` of `machine`'s history offers:
    /// nothing unless it is a terminal's start with a conversation and its
    /// folder, while no terminal there runs that conversation (as its
    /// listing says); dimmed while the agent isn't in the catalog, or
    /// isn't installed there as the new-tab menu finds it.
    fn resume_offer(&self, machine: &MachineId, what: &Happened) -> Option<Offer> {
        let (conversation, _) = resumable(what)?;
        let m = self.machines.get(machine)?;
        let terminals = m.sessions.iter().flat_map(|s| &s.terminals);
        if terminals.filter_map(|t| t.conversation.as_ref()).any(|c| c == conversation) {
            return None;
        }
        let program = conversation.program.clone();
        let Some(entry) = self.catalog.get(&program).filter(|e| e.conversation.is_some()) else {
            let why = refusals::agent_not_in_catalog(Theirs::code(&program)).into();
            return Some(Offer::Dimmed { program, why });
        };
        let Some(installed) = self.installs.of(machine) else {
            return Some(Offer::Dimmed { program, why: refusals::agents_unknown(Theirs::name(&m.name)).into() });
        };
        let why = refusals::agent_not_installed(Theirs::name(&entry.name), Theirs::name(&m.name)).into();
        Some(match conversation::conversation_run(entry, installed, Form::Resume, conversation.id.clone()) {
            Some(run) => Offer::Runs { program, run },
            None => Offer::Dimmed { program, why },
        })
    }
}

#[cfg(test)]
mod tests;
