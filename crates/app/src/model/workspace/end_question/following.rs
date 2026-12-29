//! An open question about ending following the daemon, and its answers:
//! reworded as people come and go, gone once what it asks about is, and
//! confirmed only as the person means it (Enter waits for a question the
//! app raised to be in front of them, and shows newcomers first).

use super::super::super::layout::{PaneId, WindowId};
use super::super::super::machines::MachineId;
use super::super::Workspace;
use super::super::ending::ShellTarget;
use super::super::prompt::{Asked, Prompt};
use super::super::tabs::closing::{CloseAs, TabClose};
use super::{Scope, Watched};
use yori_client::TerminalState;

impl Workspace {
    /// Each window's open question about ending, worked out again from
    /// the last listing: after `listed`'s listing was taken in, a rebuild,
    /// or a machine's reach changing.
    pub(in super::super) fn refresh_end_questions(&mut self, listed: Option<&MachineId>) {
        let windows: Vec<WindowId> = self.windows.keys().copied().collect();
        for window in windows {
            let Some(Prompt { action: Asked::EndWatched(watched), .. }) =
                self.windows.get(&window).and_then(|w| w.prompt.clone())
            else {
                continue;
            };
            let prompt = self.followed(watched, listed).map(|w| self.end_prompt(w));
            if let Some(w) = self.windows.get_mut(&window)
                && w.prompt != prompt
            {
                w.prompt = prompt;
                self.version += 1;
            }
        }
    }

    /// `watched` as it stands now, or `None` once what it asks about has
    /// gone. Who it names follows the listing, but a refusal's names stay
    /// until its machine's next listing.
    fn followed(&self, mut watched: Watched, listed: Option<&MachineId>) -> Option<Watched> {
        let panes: Vec<_> =
            self.scope_panes(&watched.scope).into_iter().filter(|p| self.layout.tab_of(*p).is_some()).collect();
        if self.scope_gone(&mut watched.scope, &panes, &watched.machine) {
            return None;
        }
        let heard = listed == Some(&watched.machine);
        if watched.from_refusal && !heard {
            return Some(watched);
        }
        watched.from_refusal = false;
        let before = watched.everyone();
        watched.named = self.named_now(&watched.machine, &watched.scope, &panes);
        let now = watched.everyone();
        for o in now.iter().filter(|o| !before.contains(o)) {
            if !watched.unseen.contains(o) {
                watched.unseen.push(o.clone());
            }
        }
        watched.unseen.retain(|o| now.contains(o));
        watched.marked.retain(|o| now.contains(o));
        Some(watched)
    }

    /// Whether what `scope` asks about is no longer running or open, pruning
    /// closed panes from a tab scope in place.
    fn scope_gone(&self, scope: &mut Scope, panes: &[PaneId], machine: &MachineId) -> bool {
        let running = |t: &_| {
            self.sessions_of(machine)
                .iter()
                .flat_map(|s| s.terminals.iter())
                .any(|l| &l.id == t && matches!(l.state, TerminalState::Running | TerminalState::Unreachable))
        };
        match scope {
            Scope::Pane(_) | Scope::End(_) => {
                let terminals = self.terminals_of(panes);
                terminals.len() != 1 || !running(&terminals[0])
            }
            Scope::Tab { tab, panes: kept } => {
                *kept = panes.to_vec();
                self.layout.tab(*tab).is_none() || panes.is_empty()
            }
            Scope::Shell { terminal, .. } => !running(terminal),
        }
    }

    /// Enter on the open question: one about ending that the app raised
    /// waits until it is in front of the person, and one whose people grew
    /// first marks the newcomers; anything else is confirmed.
    pub fn answer_enter(&mut self) {
        let Some(Prompt { action: Asked::EndWatched(watched), .. }) = self.win().prompt.clone() else {
            self.answer(true);
            return;
        };
        if watched.raised_by_answer && !self.in_front(&watched.scope) {
            return;
        }
        if watched.unseen.is_empty() {
            self.answer(true);
            return;
        }
        let mut watched = watched;
        let unseen = std::mem::take(&mut watched.unseen);
        watched.marked.extend(unseen);
        let prompt = self.end_prompt(watched);
        self.win_mut().prompt = Some(prompt);
        self.version += 1;
    }

    /// Whether what `scope` asks about is in front of the person: its pane
    /// focused, or its tab shown, in this window. A pane nobody can see is
    /// too, as its question is in the middle of the window.
    fn in_front(&self, scope: &Scope) -> bool {
        match scope {
            Scope::Pane(p) | Scope::End(p) => self.layout.stored_focus() == Some(*p),
            Scope::Tab { tab, .. } => self.layout.active().map(|t| t.id) == Some(*tab),
            Scope::Shell { .. } => true,
        }
    }

    /// The question about ending was confirmed: each of its terminals is
    /// ended, checked, naming whom it names now.
    pub(in super::super) fn confirm_end(&mut self, watched: Watched) {
        let named_for = |pane| {
            let terminal = self.panes.get(&pane).and_then(|p| p.terminal.clone());
            watched.named.iter().find(|(t, _)| Some(t) == terminal.as_ref()).map(|(_, n)| n.clone()).unwrap_or_default()
        };
        match &watched.scope {
            Scope::Pane(pane) => {
                let how = CloseAs::Confirmed { named: named_for(*pane), batch: None };
                if let Err(why) = self.close_pane_as(*pane, how) {
                    self.say(why);
                }
            }
            Scope::End(pane) => {
                let Some((terminal, named)) = watched.named.first().cloned() else { return };
                self.end_from_command(*pane, watched.machine.clone(), terminal, named);
            }
            Scope::Shell { session, terminal, what } => {
                let named = watched.named.first().map(|(_, n)| n.clone()).unwrap_or_default();
                let target = ShellTarget {
                    machine: watched.machine,
                    session: session.clone(),
                    terminal: terminal.clone(),
                    what: what.clone(),
                };
                self.end_from_shells(target, named);
            }
            Scope::Tab { panes, .. } => {
                let batch = TabClose { id: self.strip.endings.number(), panes: panes.clone() };
                let each: Vec<_> = panes.iter().map(|p| (*p, named_for(*p))).collect();
                for (pane, named) in each {
                    if self.layout.tab_of(pane).is_none() {
                        continue;
                    }
                    let how = CloseAs::Confirmed { named, batch: Some(batch.clone()) };
                    if let Err(why) = self.close_pane_as(pane, how) {
                        self.say(why);
                    }
                }
            }
        }
    }
}
