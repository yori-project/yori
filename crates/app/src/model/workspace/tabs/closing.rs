//! Closing a tab or a pane, and what that does to its terminal: ended
//! first when nobody else is on it, asked about first when someone is
//! ([`super::super::end_question`]).

use super::super::super::layout::{PaneId, TabId};
use super::super::super::machines::{Place, SessionView};
use super::super::super::pane::Status;
use super::super::super::shells::has_reachable_parent;
use super::super::super::structure::Op;
use super::super::effect::Effect;
use super::super::end_question::onlooker::Onlooker;
use super::super::ending::{EndAsked, OnRefusal};
use super::super::{AfterDraft, Workspace};
use super::{Closing, Pending};
use crate::language::Said;
use crate::language::messages::refusals;
use yori_client::{Role, TerminalState};

/// How a close treats a terminal someone else is on.
#[derive(Debug, Clone)]
pub(in super::super) enum CloseAs {
    /// ⌘W, a tab's x: ask first.
    Asking,
    /// The question was confirmed naming `named`, for the tab's close
    /// `batch` if it is one: end it, checked.
    Confirmed {
        /// Who the question named on this pane's terminal.
        named: Vec<Onlooker>,
        /// The tab's close it is part of.
        batch: Option<TabClose>,
    },
    /// A window's close: end only what nobody else is on, never asking;
    /// leave the rest running.
    Window,
}

/// One tab's close: its panes close together, each terminal ended once,
/// and its refused ends are asked about together.
#[derive(Debug, Clone)]
pub(in super::super) struct TabClose {
    /// Its number, the ends' `batch`.
    pub id: u64,
    /// The panes it closes.
    pub panes: Vec<PaneId>,
}

impl CloseAs {
    /// The panes closing with this one: none but for a tab's close.
    fn alongside(&self) -> &[PaneId] {
        match self {
            CloseAs::Confirmed { batch: Some(batch), .. } => &batch.panes,
            _ => &[],
        }
    }
}

impl Workspace {
    /// Close tab `tab` (a hovered tab's x): each of its panes as ⌘W closes
    /// it, but asked once for the whole tab when someone else is on any of
    /// its terminals.
    pub fn close_tab(&mut self, tab: TabId) -> Result<(), Said> {
        let Some(mut panes) = self.layout.tab(tab).map(|t| t.root.panes()) else {
            return Err(refusals::tab_closed().into());
        };
        // Ending the hosts can promote their viewers. Consent to end a
        // terminal must never close a promoted tab by its old pane id.
        panes.retain(|p| self.viewer_host(*p).is_none());
        if self.ask_to_close_tab(tab, &panes) {
            return Ok(());
        }
        if self.settings_tab.is_some_and(|s| panes.contains(&s)) && self.draft_holds(AfterDraft::CloseSettings) {
            return Ok(());
        }
        if let Some(dirty_pane) = panes.iter().copied().find(|p| self.viewers.get(p).is_some_and(|v| v.is_dirty())) {
            self.ask_to_close_viewer(dirty_pane);
            return Ok(());
        }
        // Nobody else seen on any: each ends naming nobody, its refusals
        // asked about together.
        let batch = TabClose { id: self.strip.endings.number(), panes: panes.clone() };
        self.close_panes(&panes, &CloseAs::Confirmed { named: Vec::new(), batch: Some(batch) })
    }

    /// Close each of `panes` still open, as `how` says.
    pub(in super::super) fn close_panes(&mut self, panes: &[PaneId], how: &CloseAs) -> Result<(), Said> {
        for pane in panes {
            if self.layout.tab_of(*pane).is_some() {
                self.close_pane_as(*pane, how.clone())?;
            }
        }
        Ok(())
    }

    /// Close `pane` (⌘W): the last pane anyone has on its terminal ends it
    /// (see [`Self::closing`]), asked first when someone else is on it. A
    /// Viewer's last tab of a session only goes from this strip.
    pub fn close_pane(&mut self, pane: PaneId) -> Result<(), Said> {
        self.require_tab_pane(pane)?;
        self.close_pane_as(pane, CloseAs::Asking)
    }

    /// Close `pane` as `how` says.
    pub(in super::super) fn close_pane_as(&mut self, pane: PaneId, how: CloseAs) -> Result<(), Said> {
        if self.win().prompt.as_ref().is_some_and(|p| p.pane == Some(pane)) {
            self.win_mut().prompt = None;
        }
        if self.close_own_view(pane, matches!(how, CloseAs::Asking)) {
            return Ok(());
        }
        let Some((place, sp)) = self.strip.pane_keys.get(&pane).cloned() else {
            return Err(refusals::pane_closed().into());
        };
        // Its machine was forgotten: it goes from this device only, nothing
        // sent, drawn as an edit that never goes.
        if self.removed(&place.machine).is_some() {
            self.strip.next_op += 1;
            let id = self.strip.next_op;
            self.strip.pending.push(Pending {
                id,
                place,
                op: Op::ClosePane(sp),
                sent: false,
                failed: true,
                held_by: None,
            });
            self.rebuild();
            self.layout_changed = true;
            return Ok(());
        }
        // An edit not sent yet that made this pane alone: drop it instead.
        let unsent = self.strip.pending.iter().position(|p| p.place == place && !p.sent && p.op.new_panes() == [sp]);
        if let Some(i) = unsent {
            self.strip.pending.remove(i);
            self.rebuild();
            self.send_ops();
            self.layout_changed = true;
            return Ok(());
        }
        if let Err(why) = self.editable(&place) {
            return self.close_not_editable(pane, place, why);
        }
        // A pane hidden while its terminal's end is answered is closing already.
        let Some(tab) = self.layout.tab_of(pane).map(|t| t.id) else {
            return Err(refusals::pane_closed().into());
        };
        self.close_editable((pane, tab), (place, sp), how);
        Ok(())
    }

    /// Close `pane` of `tab` (`sp` in `place`, which this app may edit) as
    /// `how` says: its terminal ended first, asked about, removed or left.
    fn close_editable(
        &mut self,
        (pane, tab): (PaneId, TabId),
        (place, sp): (Place, yori_client::PaneId),
        how: CloseAs,
    ) {
        let machine = place.machine.clone();
        match (self.closing_alongside(pane, how.alongside()), how) {
            (Closing::Ask(_), CloseAs::Asking) => self.ask_to_close_pane(pane),
            (Closing::End(terminal), CloseAs::Asking) => {
                let asked = EndAsked { named: Vec::new(), on_refusal: OnRefusal::Ask, batch: None };
                self.end_then_close((pane, tab), (place, sp), terminal, asked);
            }
            (Closing::End(terminal) | Closing::Ask(terminal), CloseAs::Confirmed { named, batch }) => {
                let asked = EndAsked { named, on_refusal: OnRefusal::Ask, batch: batch.map(|b| b.id) };
                self.end_then_close((pane, tab), (place, sp), terminal, asked);
            }
            (Closing::End(terminal), CloseAs::Window) => {
                let asked = EndAsked { named: Vec::new(), on_refusal: OnRefusal::KeepRunning, batch: None };
                self.end_then_close((pane, tab), (place, sp), terminal, asked);
            }
            (Closing::Remove(terminal), _) => {
                self.push_op(place, Op::ClosePane(sp));
                self.effects.push(Effect::Remove { machine, terminal });
            }
            (Closing::Leave | Closing::Ask(_), _) => {
                self.push_op(place, Op::ClosePane(sp));
            }
        }
    }

    /// A pane of this window's own (settings, the Agents view, a file
    /// viewer, a view tab) closes here alone: whether `pane` was one.
    fn close_own_view(&mut self, pane: PaneId, ask: bool) -> bool {
        if self.settings_tab == Some(pane) {
            if ask && self.draft_holds(AfterDraft::CloseSettings) {
                return true;
            }
            self.settings_tab = None;
            self.strip.settings = None;
            self.settings_closed();
            self.rebuild();
            self.layout_changed = true;
            return true;
        }
        if self.is_agents_view(pane) {
            self.close_agents_view();
            return true;
        }
        if let Some(v) = self.viewers.get(&pane) {
            if ask && v.is_dirty() {
                self.ask_to_close_viewer(pane);
            } else {
                self.close_viewer(pane);
            }
            return true;
        }
        if self.close_browser(pane) {
            return true;
        }
        self.close_view(pane)
    }

    /// A pane of a session this app may not change (`why`): a Viewer's own
    /// view of it goes whole, its last tab only from this strip.
    fn close_not_editable(
        &mut self,
        pane: PaneId,
        place: super::super::super::machines::Place,
        why: Said,
    ) -> Result<(), Said> {
        if self.strip.viewing.remove(&place) {
            self.rebuild();
            self.layout_changed = true;
            return Ok(());
        }
        let last = self.layout.tabs().iter().filter(|t| self.place_of_tab(t.id) == Some(&place)).count() == 1
            && self.layout.tab_of(pane).is_some_and(|t| self.terminal_count(t) == 1);
        if self.role(&place) == Role::Viewer && last {
            self.strip.hidden.insert(place);
            self.rebuild();
            self.layout_changed = true;
            return Ok(());
        }
        Err(why)
    }

    /// What closing `pane` does to its terminal, beyond closing the pane:
    /// one that ended or was lost is removed (a kept one too, no longer left
    /// listed); a live helper whose parent is still reachable tucks back into
    /// its parent's shells bar without ending it. It keeps running when its
    /// holder or its machine isn't answering (nobody can end it then), when
    /// another pane here shows it, and when this person may not end it (an
    /// Editor's of a terminal they didn't start). Otherwise it ends, asked
    /// first when someone else is on it ([`Workspace::on_it`]).
    pub(in super::super) fn closing(&self, pane: PaneId) -> Closing {
        self.closing_alongside(pane, &[])
    }

    /// What closing `pane` together with `alongside` (the panes of one
    /// close) does to its terminal, as [`Self::closing`] says: a pane among
    /// them showing it too doesn't keep it running, so a tab whose panes
    /// all show one watched terminal asks about it.
    pub(in super::super) fn closing_alongside(&self, pane: PaneId, alongside: &[PaneId]) -> Closing {
        let Some(p) = self.panes.get(&pane) else { return Closing::Leave };
        let Some(terminal) = p.terminal.clone() else { return Closing::Leave };
        let found = self
            .sessions_of(&p.machine)
            .iter()
            .find_map(|s| s.terminals.iter().find(|t| t.id == terminal).map(|t| (s, t)));
        let listed = found.map(|(_, t)| t);
        if Self::terminal_gone(&p.status, listed.map(|t| &t.state)) {
            return Closing::Remove(terminal);
        }
        if Self::tucks_into_parent(found) {
            return Closing::Leave;
        }
        if !self.can_end_on_close(pane, &terminal, listed, alongside) {
            return Closing::Leave;
        }
        if self.on_it(&p.machine, &terminal).is_empty() { Closing::End(terminal) } else { Closing::Ask(terminal) }
    }

    /// Whether a live helper's parent is still reachable in its session, so
    /// closing its pane tucks it back into its parent instead of ending it.
    fn tucks_into_parent(found: Option<(&SessionView, &yori_client::Terminal)>) -> bool {
        let Some((session, terminal)) = found else { return false };
        terminal.state != TerminalState::Lost && has_reachable_parent(session, terminal)
    }

    /// Whether a pane's terminal has already exited or been lost and should be
    /// removed on close.
    fn terminal_gone(status: &Status, state: Option<&TerminalState>) -> bool {
        matches!(status, Status::Exited(_) | Status::Lost | Status::LostKept)
            || matches!(state, Some(TerminalState::Exited { .. } | TerminalState::LostKept))
    }

    /// Whether closing `pane` (with `alongside`) may end its live `terminal`:
    /// reachable, shown nowhere else, and allowed by this person's role.
    fn can_end_on_close(
        &self,
        pane: PaneId,
        terminal: &yori_client::TerminalId,
        listed: Option<&yori_client::Terminal>,
        alongside: &[PaneId],
    ) -> bool {
        let Some(p) = self.panes.get(&pane) else { return false };
        let reachable = matches!(p.status, Status::Live | Status::Attaching | Status::Reconnecting)
            && listed.map(|t| &t.state) != Some(&TerminalState::Unreachable)
            && !self.dulled(&p.machine);
        reachable && !self.shown_elsewhere(pane, terminal, alongside) && self.may_end(pane, listed)
    }

    /// Whether a tab's pane here other than `pane` and those of its close
    /// (`alongside`) shows `terminal` (of `pane`'s machine): one hidden while
    /// its end is answered doesn't, and a `terminal` block only looks at it.
    fn shown_elsewhere(&self, pane: PaneId, terminal: &yori_client::TerminalId, alongside: &[PaneId]) -> bool {
        let Some(machine) = self.panes.get(&pane).map(|p| &p.machine) else { return false };
        let mut showing = self.panes.showing(machine, terminal).filter(|pane| self.strip.pane_keys.contains_key(pane));
        showing.any(|other| other != pane && !alongside.contains(&other) && !self.strip.endings.hides(other))
    }

    /// Whether this person may end `pane`'s terminal (`listed`), as its
    /// machine lists their role and who started it: an Owner any, an
    /// Editor the ones they started. The daemon still decides every end.
    fn may_end(&self, pane: PaneId, listed: Option<&yori_client::Terminal>) -> bool {
        match self.panes.get(&pane).and_then(|p| self.role_in_pane(p)) {
            Some(Role::Owner) | None => true,
            Some(Role::Editor) => listed.and_then(|t| t.started_by.as_ref()).is_some_and(|p| p.is_you),
            Some(Role::Viewer) => false,
        }
    }
}
