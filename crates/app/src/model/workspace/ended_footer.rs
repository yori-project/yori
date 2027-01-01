//! A watcher told who ended a terminal: when a pane here goes with a list
//! because its machine ended and removed its terminal (never this app's
//! own close, whose pane is gone before), the footer says who did it, as
//! the daemon tells it, or, from a daemon that doesn't say, that it ended.
//! A pane can go before its terminal is listed ended (an older app's close
//! can come before the end it follows is listed): on a machine that says
//! who ends terminals, its end is then said with the list or removal that
//! tells it. Elsewhere it isn't waited for: there a later exit can't be
//! told from the program ending by itself, long after a close that ended
//! nothing.

use super::super::layout::PaneId;
use super::super::machines::MachineId;
use super::Workspace;
use super::end_question::words::ended_line;
use crate::language::{Message, Said};
use std::collections::BTreeSet;
use yori_client::{Person, Removal, Session, TerminalId, TerminalState};

/// What machines have said of ended terminals, for the footer.
#[derive(Debug, Default)]
pub(super) struct EndedNews {
    /// Machines whose daemons say who ends terminals.
    checks_ends: BTreeSet<MachineId>,
    /// Terminals taken off a machine's list, with who had ended each, kept
    /// until a list without them is taken in.
    removed: Vec<(MachineId, TerminalId, Option<Person>)>,
    /// Terminals whose pane here went while they still ran, on machines
    /// that say who ends terminals: their end, once told, is said.
    awaited: Vec<Shown>,
}

impl EndedNews {
    /// Machine `machine` was forgotten: nothing more of it is told.
    pub fn forget_machine(&mut self, machine: &MachineId) {
        self.checks_ends.remove(machine);
        self.removed.retain(|(m, ..)| m != machine);
        self.awaited.retain(|a| &a.machine != machine);
    }
}

/// A terminal as a pane here showed it: what the footer names it by.
#[derive(Debug, Clone)]
struct Shown {
    machine: MachineId,
    terminal: TerminalId,
    what: Said,
    session: Said,
}

/// What a list about to be taken in tells the footer: lines to say now,
/// and, for each pane of its machine, what to say or await if the pane
/// goes with it.
#[derive(Debug, Default)]
pub(super) struct EndedLines {
    /// Ends of terminals whose panes went before.
    now: Vec<Message>,
    /// Panes whose terminals ended, each with its line.
    if_gone: Vec<(PaneId, Message)>,
    /// Panes whose terminals still run.
    running: Vec<(PaneId, Shown)>,
}

/// How a terminal stands in a list, for the footer.
enum Standing {
    /// Listed, not ended.
    Running,
    /// Ended: by a person, as its daemon says, or `None`, unsaid.
    Ended(Option<Person>),
    /// Gone from the list, with no removal telling it ended.
    Gone,
}

impl Workspace {
    /// Whether `machine`'s daemon says who ends terminals: without it, an
    /// ended terminal's footer doesn't name anyone.
    pub fn on_checks_ends(&mut self, machine: &MachineId, checks: bool) {
        match checks {
            true => self.ended_news.checks_ends.insert(machine.clone()),
            false => self.ended_news.checks_ends.remove(machine),
        };
    }

    /// Whether `machine`'s daemon checks an end before it ends a terminal.
    pub(super) fn checks_ends(&self, machine: &MachineId) -> bool {
        self.ended_news.checks_ends.contains(machine)
    }

    /// A terminal was taken off `machine`'s list, told before the list
    /// without it.
    pub fn on_removed(&mut self, machine: &MachineId, removal: Removal) {
        if let Removal::Removed { terminal, ended_by, .. } = removal {
            self.ended_news.removed.push((machine.clone(), terminal, ended_by));
        }
    }

    /// What `sessions` (`machine`'s list about to be taken in, with the
    /// removals told before it) tells the footer. Taken before the list,
    /// so a pane's session is still named.
    pub(super) fn ended_lines(&mut self, machine: &MachineId, sessions: &[Session]) -> EndedLines {
        let removed = self.take_removed(machine, sessions);
        let checks = self.checks_ends(machine);
        let mut lines = EndedLines { now: self.awaited_ends(machine, sessions, &removed), ..EndedLines::default() };
        for (pane, terminal) in self.panes_of(machine) {
            let (what, session) = self.what_and_session(pane);
            let by = match standing(&terminal, sessions, &removed) {
                Standing::Running => {
                    lines.running.push((pane, Shown { machine: machine.clone(), terminal, what, session }));
                    continue;
                }
                Standing::Ended(by) => by,
                // Gone untold: it ended only if it was listed exited, by
                // whom that list said.
                Standing::Gone => match self.listed_ended_by(machine, &terminal) {
                    Some(by) => by,
                    None => continue,
                },
            };
            lines.if_gone.extend(line_of(by, checks, (what, session)).map(|line| (pane, line)));
        }
        lines
    }

    /// Say what a list taken in told: each line of a pane that has gone,
    /// one line each, the footer showing the last; await the end of each
    /// terminal still running whose pane has gone, where its machine says
    /// who ends terminals.
    pub(super) fn say_ended(&mut self, lines: EndedLines) {
        for line in lines.now {
            self.say(line);
        }
        for (pane, line) in lines.if_gone {
            if !self.panes.contains_key(&pane) {
                self.say(line);
            }
        }
        for (pane, shown) in lines.running {
            if !self.panes.contains_key(&pane) && self.ended_news.checks_ends.contains(&shown.machine) {
                self.ended_news.awaited.push(shown);
            }
        }
    }

    /// The lines for `machine`'s awaited terminals that `sessions` and
    /// `removed` say ended, no longer awaited; one shown here again, or
    /// gone untold, is awaited no more either.
    fn awaited_ends(
        &mut self,
        machine: &MachineId,
        sessions: &[Session],
        removed: &[(TerminalId, Option<Person>)],
    ) -> Vec<Message> {
        let checks = self.checks_ends(machine);
        let (here, elsewhere): (Vec<Shown>, Vec<Shown>) =
            std::mem::take(&mut self.ended_news.awaited).into_iter().partition(|a| &a.machine == machine);
        self.ended_news.awaited = elsewhere;
        let unshown: Vec<Shown> = here.into_iter().filter(|a| !self.shows(machine, &a.terminal)).collect();
        let mut lines = Vec::new();
        for a in unshown {
            match standing(&a.terminal, sessions, removed) {
                Standing::Running => self.ended_news.awaited.push(a),
                Standing::Ended(by) => lines.extend(line_of(by, checks, (a.what.clone(), a.session.clone()))),
                Standing::Gone => {}
            }
        }
        lines
    }

    /// The removals told of `machine` whose terminals `sessions` lists no
    /// more, taken. One it still lists is kept for the list without it: the
    /// list task reads the removals after the list they come with, so a
    /// removal can come before its terminal leaves the list.
    fn take_removed(&mut self, machine: &MachineId, sessions: &[Session]) -> Vec<(TerminalId, Option<Person>)> {
        let listed = |t: &TerminalId| sessions.iter().flat_map(|s| &s.terminals).any(|x| &x.id == t);
        let news = &mut self.ended_news.removed;
        let (here, rest) = std::mem::take(news).into_iter().partition(|(m, t, _)| m == machine && !listed(t));
        *news = rest;
        here.into_iter().map(|(_, t, by)| (t, by)).collect()
    }

    /// Each pane of `machine` with its terminal, but those hidden while
    /// this app's own end of their terminal is answered.
    fn panes_of(&self, machine: &MachineId) -> Vec<(PaneId, TerminalId)> {
        self.panes
            .shown()
            .filter(|(id, p)| &p.machine == machine && !self.strip.endings.hides(*id))
            .filter_map(|(id, p)| Some((id, p.terminal.clone()?)))
            .collect()
    }

    /// Whether a pane here shows `terminal` of `machine`.
    fn shows(&self, machine: &MachineId, terminal: &TerminalId) -> bool {
        self.panes.values().any(|p| &p.machine == machine && p.terminal.as_ref() == Some(terminal))
    }

    /// Who ended `terminal`, if `machine`'s last list had it exited (as
    /// that list says: `None` inside for nobody said).
    fn listed_ended_by(&self, machine: &MachineId, terminal: &TerminalId) -> Option<Option<Person>> {
        self.sessions_of(machine).iter().flat_map(|s| &s.terminals).find(|t| &t.id == terminal).and_then(|t| {
            match &t.state {
                TerminalState::Exited { ended_by, .. } => Some(ended_by.clone()),
                _ => None,
            }
        })
    }
}

/// How `terminal` stands in `sessions`, with the removals told before
/// them: listed exited (by whom it says), else listed, else removed (by
/// whom its removal says had ended it), else gone.
fn standing(terminal: &TerminalId, sessions: &[Session], removed: &[(TerminalId, Option<Person>)]) -> Standing {
    let listed = sessions.iter().flat_map(|s| &s.terminals).find(|t| &t.id == terminal);
    match listed.map(|t| &t.state) {
        Some(TerminalState::Exited { ended_by, .. }) => Standing::Ended(ended_by.clone()),
        Some(_) => Standing::Running,
        None => match removed.iter().find(|(t, _)| t == terminal) {
            Some((_, by)) => Standing::Ended(by.clone()),
            None => Standing::Gone,
        },
    }
}

/// The footer's line for `what` in `session`, ended by `by`, on a machine
/// that says who ends terminals (`checks`) or not: none when the person
/// did it on this device, or when its machine says nobody did (its
/// program ended by itself).
fn line_of(by: Option<Person>, checks: bool, (what, session): (Said, Said)) -> Option<Message> {
    match by {
        Some(person) if person.is_this_device => None,
        Some(person) => Some(ended_line(Some(&person), what, session)),
        None if checks => None,
        None => Some(ended_line(None, what, session)),
    }
}

#[cfg(test)]
mod tests;
