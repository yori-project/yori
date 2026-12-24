//! The question asked before ending a terminal someone else is on: by ⌘W,
//! a tab's close, End terminal, or a refused end. It holds what it is
//! about and whom it names, never fixed words: its words follow the
//! daemon's listing while it is open ([`Workspace::refresh_end_questions`]),
//! and confirming sends exactly the people it names then.

mod following;
pub mod onlooker;
pub mod words;

use super::super::layout::{PaneId, TabId, WindowId};
use super::super::machines::MachineId;
use super::Workspace;
use super::ending::ShellTarget;
use super::prompt::{Asked, Prompt};
use super::tabs::Closing;
use crate::language::messages::{ending, panes};
use crate::language::{Said, Theirs};
use onlooker::Onlooker;
use yori_client::TerminalId;

/// What a question about ending is asked about.
#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    /// Closing a pane.
    Pane(PaneId),
    /// Closing these panes of a tab.
    Tab {
        /// The tab.
        tab: TabId,
        /// The panes to close.
        panes: Vec<PaneId>,
    },
    /// End terminal, asked in a pane.
    End(PaneId),
    /// End a helper shell from the shells panel.
    Shell {
        /// The helper's session, as it is called.
        session: Said,
        /// The helper terminal id.
        terminal: TerminalId,
        /// The helper's display name.
        what: String,
    },
}

/// A question about ending terminals someone else is on.
#[derive(Debug, Clone, PartialEq)]
pub struct Watched {
    /// Their machine.
    pub machine: MachineId,
    /// What it is about.
    pub scope: Scope,
    /// Each terminal it would end, with who is on it now, in the listing's
    /// order: what confirm sends.
    pub named: Vec<(TerminalId, Vec<Onlooker>)>,
    /// Newcomers the words mark, once the person was shown them.
    pub marked: Vec<Onlooker>,
    /// Newcomers since it was asked, not marked yet: Enter marks them first.
    pub unseen: Vec<Onlooker>,
    /// The app raised it from a refusal, not the person's own key: Enter
    /// waits until it is in front of them.
    pub raised_by_answer: bool,
    /// `named` came from the refusal, and no listing has been taken in
    /// since.
    pub from_refusal: bool,
}

impl Watched {
    /// A question the person's own close or End terminal raised.
    fn asked(machine: MachineId, scope: Scope, named: Vec<(TerminalId, Vec<Onlooker>)>) -> Watched {
        Watched {
            machine,
            scope,
            named,
            marked: Vec::new(),
            unseen: Vec::new(),
            raised_by_answer: false,
            from_refusal: false,
        }
    }

    /// A question the daemon's refusal raised, naming whom it said.
    fn refused(machine: MachineId, scope: Scope, named: Vec<(TerminalId, Vec<Onlooker>)>) -> Watched {
        Watched { raised_by_answer: true, from_refusal: true, ..Watched::asked(machine, scope, named) }
    }

    /// Everyone it names, once each, in order.
    fn everyone(&self) -> Vec<Onlooker> {
        let mut all: Vec<Onlooker> = Vec::new();
        for o in self.named.iter().flat_map(|(_, n)| n) {
            if !all.contains(o) {
                all.push(o.clone());
            }
        }
        all
    }
}

impl Workspace {
    /// Who is on `terminal` of `machine` now, other than this app's own
    /// connection, as its last listing says (the machine's owners named
    /// after the machine).
    pub(super) fn on_it(&self, machine: &MachineId, terminal: &TerminalId) -> Vec<Onlooker> {
        let Some(t) = self.sessions_of(machine).iter().flat_map(|s| s.terminals.iter()).find(|t| &t.id == terminal)
        else {
            return Vec::new();
        };
        let owners = self.machines.get(machine).map(|m| m.name.as_str()).unwrap_or_default();
        onlooker::onlookers_of(t, owners)
    }

    /// Ask, in `pane`, before closing it: someone else is on its terminal.
    pub(super) fn ask_to_close_pane(&mut self, pane: PaneId) {
        let Some(watched) = self.question_about(Scope::Pane(pane)) else { return };
        let window = self.layout.current();
        self.set_end_question(window, watched);
    }

    /// Ask once before closing `panes` of `tab`, when someone else is on
    /// any of their terminals: whether it asked. It asks in the tab's
    /// window, the tab shown and its window brought forward first.
    pub(super) fn ask_to_close_tab(&mut self, tab: TabId, panes: &[PaneId]) -> bool {
        if !panes.iter().any(|p| matches!(self.closing_alongside(*p, panes), Closing::Ask(_))) {
            return false;
        }
        self.show_tab(tab);
        let Some(watched) = self.question_about(Scope::Tab { tab, panes: panes.to_vec() }) else { return false };
        let window = self.layout.window_of(tab).unwrap_or(self.layout.current());
        self.set_end_question(window, watched);
        true
    }

    /// End terminal's question, in `pane`, naming whoever is on it.
    pub(super) fn ask_to_end_in(&mut self, pane: PaneId) {
        let Some(watched) = self.question_about(Scope::End(pane)) else { return };
        let window = self.layout.current();
        self.set_end_question(window, watched);
    }

    /// A close's end was refused, `people` on `terminal`: `pane` is back,
    /// and is asked about.
    pub(super) fn ask_refused(&mut self, pane: PaneId, terminal: &TerminalId, people: Vec<Onlooker>) {
        let Some(machine) = self.panes.get(&pane).map(|p| p.machine.clone()) else { return };
        self.ask_after_refusal(Watched::refused(machine, Scope::Pane(pane), vec![(terminal.clone(), people)]));
    }

    /// The refused ends of one tab's close, asked about together: the tab
    /// question over them, or the pane question for one.
    pub(super) fn ask_refused_together(&mut self, refused: Vec<super::ending::Refused>) {
        let back: Vec<(PaneId, TerminalId, Vec<Onlooker>)> = refused
            .into_iter()
            .filter(|r| self.layout.tab_of(r.pane).is_some())
            .filter_map(|r| Some((r.pane, self.panes.get(&r.pane)?.terminal.clone()?, r.people)))
            .collect();
        let [(first, ..), ..] = back.as_slice() else { return };
        let first = *first;
        let (Some(tab), Some(machine)) =
            (self.layout.tab_of(first).map(|t| t.id), self.panes.get(&first).map(|p| p.machine.clone()))
        else {
            return;
        };
        let scope = match back.as_slice() {
            [_] => Scope::Pane(first),
            _ => Scope::Tab { tab, panes: back.iter().map(|(p, ..)| *p).collect() },
        };
        self.ask_after_refusal(Watched::refused(machine, scope, named_once(back)));
    }

    /// End terminal's end was refused, `people` on `terminal`: asked again,
    /// naming them.
    pub(super) fn ask_end_again(
        &mut self,
        pane: PaneId,
        machine: &MachineId,
        terminal: &TerminalId,
        people: Vec<Onlooker>,
    ) {
        let named = vec![(terminal.clone(), people)];
        self.ask_after_refusal(Watched::refused(machine.clone(), Scope::End(pane), named));
    }

    /// Ask before ending a watched helper shell from the shells panel.
    pub(super) fn ask_to_end_shell(&mut self, target: ShellTarget, people: Vec<Onlooker>) {
        let ShellTarget { machine, session, terminal, what } = target;
        let scope = Scope::Shell { session, terminal: terminal.clone(), what };
        let window = self.layout.current();
        self.set_end_question(window, Watched::asked(machine, scope, vec![(terminal, people)]));
    }

    /// A helper shell's end from the shells panel was refused because `people`
    /// are on it: ask again naming them, or report them in the footer if
    /// another prompt is already open.
    pub(super) fn ask_end_shell_again(&mut self, target: ShellTarget, people: Vec<Onlooker>) {
        let window = self.layout.current();
        if self.windows.get(&window).is_some_and(|w| w.prompt.is_some()) {
            self.say(words::watching_line(&people));
            return;
        }
        let ShellTarget { machine, session, terminal, what } = target;
        let scope = Scope::Shell { session, terminal: terminal.clone(), what };
        self.set_end_question(window, Watched::refused(machine, scope, vec![(terminal, people)]));
    }

    /// Ask `watched`, raised by a refusal, in its panes' window, their tab
    /// shown and the window brought forward so the question is seen where
    /// it is asked; under another question there, each pane's bar says who
    /// is on it instead.
    fn ask_after_refusal(&mut self, watched: Watched) {
        let panes = self.scope_panes(&watched.scope);
        let Some(tab) = panes.first().and_then(|p| self.layout.tab_of(*p)).map(|t| t.id) else { return };
        let window = self.layout.window_of(tab).unwrap_or(self.layout.current());
        if self.windows.get(&window).is_some_and(|w| w.prompt.is_some()) {
            for (pane, (_, people)) in panes.iter().zip(&watched.named) {
                self.say_in_bar(*pane, words::watching_line(people));
            }
            return;
        }
        // Its focus in the tab stays: Enter waits until the person is on
        // its pane.
        self.show_tab(tab);
        self.set_end_question(window, watched);
    }

    /// A fresh question about `scope`, naming who is on its terminals now.
    fn question_about(&self, scope: Scope) -> Option<Watched> {
        let first = match &scope {
            Scope::Pane(p) | Scope::End(p) => *p,
            Scope::Tab { panes, .. } => *panes.first()?,
            Scope::Shell { .. } => return None,
        };
        let machine = self.panes.get(&first)?.machine.clone();
        let named = self.named_now(&machine, &scope, &self.scope_panes(&scope));
        Some(Watched::asked(machine, scope, named))
    }

    /// Each terminal of `panes` that `scope` would end, with who is on it
    /// now: for a tab's close, only those its close ends or asks about.
    fn named_now(&self, machine: &MachineId, scope: &Scope, panes: &[PaneId]) -> Vec<(TerminalId, Vec<Onlooker>)> {
        if let Scope::Shell { terminal, .. } = scope {
            return vec![(terminal.clone(), self.on_it(machine, terminal))];
        }
        let ending: Vec<PaneId> = match scope {
            Scope::Tab { .. } => panes
                .iter()
                .copied()
                .filter(|p| matches!(self.closing_alongside(*p, panes), Closing::End(_) | Closing::Ask(_)))
                .collect(),
            Scope::Pane(_) | Scope::End(_) => panes.to_vec(),
            Scope::Shell { .. } => Vec::new(),
        };
        self.terminals_of(&ending).into_iter().map(|t| (t.clone(), self.on_it(machine, &t))).collect()
    }

    /// The panes `scope` is about.
    fn scope_panes(&self, scope: &Scope) -> Vec<PaneId> {
        match scope {
            Scope::Pane(p) | Scope::End(p) => vec![*p],
            Scope::Tab { panes, .. } => panes.clone(),
            Scope::Shell { .. } => Vec::new(),
        }
    }

    /// The terminals `panes` show, once each, in their order.
    fn terminals_of(&self, panes: &[PaneId]) -> Vec<TerminalId> {
        let mut out: Vec<TerminalId> = Vec::new();
        for t in panes.iter().filter_map(|p| self.panes.get(p)?.terminal.clone()) {
            if !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    /// Ask `watched` in `window`, its words worked out now.
    fn set_end_question(&mut self, window: WindowId, watched: Watched) {
        let prompt = self.end_prompt(watched);
        if let Some(w) = self.windows.get_mut(&window) {
            w.prompt = Some(prompt);
        }
        self.version += 1;
    }

    /// The prompt asking `watched`: its words, its confirm, and why confirm
    /// is dimmed, if it is.
    pub(super) fn end_prompt(&self, watched: Watched) -> Prompt {
        let everyone = watched.everyone();
        let w = match &watched.scope {
            Scope::Pane(_) => words::pane_question(&everyone, &watched.marked),
            // A tab of one terminal is asked about as its pane is.
            Scope::Tab { .. } if watched.named.len() == 1 => words::pane_question(&everyone, &watched.marked),
            Scope::Tab { .. } => {
                let watched_terminals = watched.named.iter().filter(|(_, n)| !n.is_empty()).count();
                words::tab_question(&everyone, &watched.marked, watched_terminals)
            }
            Scope::End(pane) => {
                let (what, session) = self.what_and_session(*pane);
                words::end_terminal_question(what, session, &everyone, &watched.marked)
            }
            Scope::Shell { session, what, .. } => {
                let what = Theirs::name(what).into();
                words::end_terminal_question(what, session.clone(), &everyone, &watched.marked)
            }
        };
        let pane = match &watched.scope {
            Scope::Pane(p) | Scope::End(p) => Some(*p),
            Scope::Tab { .. } | Scope::Shell { .. } => None,
        };
        Prompt {
            text: w.text,
            confirm: w.confirm.into(),
            dimmed: self.not_answering(&watched.machine),
            action: Asked::EndWatched(watched),
            pane,
        }
    }

    /// Why `machine` can't end anything now, while it isn't answering.
    fn not_answering(&self, machine: &MachineId) -> Option<Said> {
        if !self.dulled(machine) {
            return None;
        }
        self.machine_note(machine).or_else(|| self.waiting_note(machine))
    }

    /// What runs in `pane`, as its bar names it, and its session's name.
    pub(super) fn what_and_session(&self, pane: PaneId) -> (Said, Said) {
        let Some(p) = self.panes.get(&pane) else {
            return (panes::terminal().into(), ending::this_session().into());
        };
        let session = self
            .sessions_of(&p.machine)
            .iter()
            .find(|s| Some(&s.id) == p.session.as_ref())
            .map(|s| s.name.clone())
            .or_else(|| p.name.clone())
            .map_or_else(|| ending::this_session().into(), |name| Theirs::name(name).into());
        (p.shown_title(), session)
    }
}

/// Each terminal of `back` (refused panes) with who is on it, once: one
/// shown in several of the panes is named once.
fn named_once(back: Vec<(PaneId, TerminalId, Vec<Onlooker>)>) -> Vec<(TerminalId, Vec<Onlooker>)> {
    let mut named: Vec<(TerminalId, Vec<Onlooker>)> = Vec::new();
    for (_, t, people) in back {
        if !named.iter().any(|(n, _)| *n == t) {
            named.push((t, people));
        }
    }
    named
}

#[cfg(test)]
pub(super) mod tests;
