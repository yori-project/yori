//! The two homes of a session's tabs: a shared session's
//! are its machine's, a solo session's this device's own, and the switches
//! between the two.

use super::super::super::machines::{MachineId, Place};
use super::super::super::structure::{self as st, Op};
use super::super::Workspace;
use super::{Own, Pending, read_only_tab};
use crate::model::machines::SessionView;
use std::collections::{BTreeMap, BTreeSet};
use yori_client::{PaneId as SPaneId, Role, TabId as STabId, TerminalId, TerminalState};

impl Workspace {
    /// Machine `machine` listed its sessions: what this
    /// device keeps of each follows what its daemon says.
    /// - A shared session's structure is copied as this device's own, so
    ///   that once it goes solo nothing moves. What this person closes leaves
    ///   the copy as the close is sent, so it is never given back.
    /// - A solo session's own tabs lose the panes of terminals no longer
    ///   listed (as its machine's structure did), and each terminal new to
    ///   it gets a tab of its own at the end of its group; a helper stays in no
    ///   tab until opened.
    /// - A solo session this strip showed before, with no layout of its own
    ///   here (its machine's structure was dropped), shows its
    ///   terminals side by side.
    /// - A shared session with no tabs yet is given this device's own, once,
    ///   by an Owner's device that keeps a layout of it; the daemon takes the
    ///   first and refuses the rest.
    /// - The layout of a session no longer listed goes, with the tabs a
    ///   later release added to it.
    pub(in super::super) fn settle_homes(&mut self, machine: &MachineId) {
        let Some(m) = self.machines.get(machine) else { return };
        if !m.listed {
            return;
        }
        let sessions = m.sessions.clone();
        let before: Vec<(Place, Own)> =
            self.strip.own.iter().filter(|(p, _)| &p.machine == machine).map(|(p, o)| (p.clone(), o.clone())).collect();
        // A terminal this app took private is there now.
        self.adopt_private(machine, &sessions);
        self.strip.own.retain(|p, o| &p.machine != machine || !o.listed || sessions.iter().any(|s| s.id == p.session));
        let before_kept = self.strip.kept.len();
        self.strip.kept.retain(|p, _| &p.machine != machine || sessions.iter().any(|s| s.id == p.session));
        for s in &sessions {
            let place = Place::new(machine.clone(), s.id.clone());
            let listed = listed_terminals(s);
            match s.shared {
                true if !s.structure.tabs.is_empty() => {
                    self.adopt_viewed_terminals(&place, &st::tabs_of(&s.structure));
                    self.copy_shared(&place, s, listed);
                }
                true => self.offer_own(&place, s),
                false if self.role(&place) == Role::Owner => {
                    self.strip.offered.remove(&place);
                    self.settle_solo(&place, s, listed);
                }
                false => self.keep_as_removed(&place, s, listed),
            }
        }
        let after: Vec<(Place, Own)> =
            self.strip.own.iter().filter(|(p, _)| &p.machine == machine).map(|(p, o)| (p.clone(), o.clone())).collect();
        let same = before.len() == after.len()
            && before.iter().all(|(p, o)| self.strip.own.get(p) == Some(o))
            && before_kept == self.strip.kept.len();
        if !same {
            self.layout_changed = true;
        }
    }

    /// This device's copy of shared session `s` at `place`: its machine's
    /// tabs, less what this person's closes on their way there take out.
    fn copy_shared(&mut self, place: &Place, s: &SessionView, known: BTreeSet<TerminalId>) {
        let mut tabs = st::tabs_of(&s.structure);
        for p in self.strip.pending.iter().filter(|p| &p.place == place && p.sent && p.op.closes()) {
            st::apply(&mut tabs, &p.op);
        }
        self.keep_own(place, Own { tabs, known, listed: true });
    }

    /// A close of a pane at `place` was refused, so it is in this device's
    /// copy again.
    pub(super) fn copy_shared_again(&mut self, place: &Place) {
        let Some(s) = self.place_session(place).filter(|s| s.shared && !s.structure.tabs.is_empty()).cloned() else {
            return;
        };
        self.copy_shared(place, &s, listed_terminals(&s));
    }

    /// This person closes what `op` does at `place`: it leaves this device's
    /// layout of the session.
    pub(super) fn close_in_own(&mut self, place: &Place, op: &Op) {
        if let Some(mut own) = self.strip.own.remove(place) {
            st::apply(&mut own.tabs, op);
            self.keep_own(place, own);
        }
    }

    /// Keep `own` as this device's layout of the session at `place`: none
    /// once it has no tab.
    fn keep_own(&mut self, place: &Place, own: Own) {
        if own.tabs.is_empty() {
            self.strip.own.remove(place);
        } else {
            self.strip.own.insert(place.clone(), own);
        }
    }

    // The temporary viewer tab already owns an attachment to each
    // terminal. Reopening it under the owner's new pane key would race
    // the asynchronous detach of that same terminal.
    fn adopt_viewed_terminals(&mut self, place: &Place, tabs: &[st::STab]) {
        if !self.strip.viewing.remove(place) {
            return;
        }
        let mut previous = BTreeMap::new();
        self.strip.pane_ids.retain(|(home, _), id| {
            if home != place {
                return true;
            }
            if let Some(terminal) = self.panes.get(id).and_then(|p| p.terminal.clone()) {
                previous.insert(terminal, *id);
            }
            false
        });
        for tab in tabs {
            for (key, terminal) in tab.root.panes() {
                let Some(id) = terminal.and_then(|t| previous.remove(t)) else { continue };
                self.strip.pane_keys.insert(id, (place.clone(), key));
                self.strip.pane_ids.insert((place.clone(), key), id);
                let Some(old) = self.layout.tab_of(id).filter(|t| t.stored_focus() == id) else { continue };
                let next = (place.clone(), tab.id);
                if let Some(prior) = self.strip.tab_keys.insert(old.id, next.clone()) {
                    self.strip.tab_ids.remove(&prior);
                }
                self.strip.tab_ids.insert(next, old.id);
            }
        }
    }

    /// A member is told session `s` at `place` is solo: their role there
    /// is being taken away, and its machine drops its structure before it
    /// closes their connection. What this strip shows of it
    /// is this device's own from now on: the
    /// copy of the shared structure, or, if no Owner's device had
    /// given it tabs, its terminals side by side as shown. It never follows
    /// its terminals or gains a tab, and goes with its last pane closed.
    fn keep_as_removed(&mut self, place: &Place, s: &SessionView, listed: BTreeSet<TerminalId>) {
        let shows = self.strip.order.contains(place) && !self.strip.hidden.contains(place);
        if !self.strip.own.contains_key(place) && shows {
            let tabs = if !s.structure.tabs.is_empty() {
                st::tabs_of(&s.structure)
            } else if self.strip.viewing.contains(place) {
                read_only_tab(s)
            } else {
                Vec::new()
            };
            if !tabs.is_empty() {
                self.strip.own.insert(place.clone(), Own { tabs, known: listed, listed: true });
            }
        }
        if self.strip.own.contains_key(place) {
            self.strip.viewing.remove(place);
        }
    }

    /// Solo session `s` at `place` as listed: its own tabs follow its
    /// terminals ([`Workspace::settle_homes`]).
    fn settle_solo(&mut self, place: &Place, s: &SessionView, listed: BTreeSet<TerminalId>) {
        // A terminal this app is starting for it isn't known yet: nothing
        // is placed until it is.
        let starting = self.strip.pending.iter().any(|p| &p.place == place && !p.failed && p.op.waits_for().is_some());
        let Some(mut own) = self.strip.own.get(place).cloned() else {
            let showed = self.strip.order.contains(place) && !self.strip.hidden.contains(place);
            if showed
                && !starting
                && !self.strip.pending.iter().any(|p| &p.place == place)
                && let Some(tab) = self.side_by_side(s)
            {
                self.strip.own.insert(place.clone(), Own { tabs: vec![tab], known: listed, listed: true });
            }
            return;
        };
        own.listed = true;
        // Panes go with their terminals.
        let gone: Vec<SPaneId> = own
            .tabs
            .iter()
            .flat_map(|t| t.root.panes())
            .filter(|(_, t)| t.is_some_and(|t| !listed.contains(t)))
            .map(|(p, _)| p)
            .collect();
        for pane in gone {
            st::apply(&mut own.tabs, &Op::ClosePane(pane));
        }
        if !starting {
            let shown: BTreeSet<TerminalId> =
                own.tabs.iter().flat_map(|t| t.root.panes()).filter_map(|(_, t)| t.cloned()).collect();
            let new = s.terminals.iter().filter(|t| {
                listed.contains(&t.id) && !own.known.contains(&t.id) && !shown.contains(&t.id) && t.parent.is_none()
            });
            for t in new {
                let op = Op::AddTab {
                    tab: STabId::fresh(),
                    pane: SPaneId::fresh(),
                    terminal: Some(t.id.clone()),
                    before: None,
                };
                st::apply(&mut own.tabs, &op);
            }
            own.known = listed;
        }
        self.keep_own(place, own);
    }

    /// Shared session `s` at `place` has no tabs yet: an Owner's device
    /// that keeps a layout of it gives it that as its first, once, before any
    /// edit of its own waiting there.
    fn offer_own(&mut self, place: &Place, s: &SessionView) {
        if s.structure.read_only.is_some()
            || self.strip.offered.contains(place)
            || self.role(place) != Role::Owner
            || self.strip.pending.iter().any(|p| &p.place == place && matches!(p.op, Op::Begin(_)))
        {
            return;
        }
        // A terminal that has ended is given no pane: its end and its
        // removal come apart, and its close may have emptied the structure.
        // One this app ended counts as ended before the list says so.
        let listed: BTreeSet<&TerminalId> = s
            .terminals
            .iter()
            .filter(|t| !matches!(t.state, TerminalState::Exited { .. } | TerminalState::Lost))
            .filter(|t| !self.strip.endings.ended_here(&place.machine, &t.id))
            .map(|t| &t.id)
            .collect();
        let Some(own) = self.strip.own.get(place) else { return };
        let mut tabs = own.tabs.clone();
        let gone: Vec<SPaneId> = tabs
            .iter()
            .flat_map(|t| t.root.panes())
            .filter(|(_, t)| t.is_none_or(|t| !listed.contains(t)))
            .map(|(p, _)| p)
            .collect();
        for pane in gone {
            st::apply(&mut tabs, &Op::ClosePane(pane));
        }
        if tabs.is_empty() {
            return;
        }
        self.strip.offered.insert(place.clone());
        self.strip.next_op += 1;
        let id = self.strip.next_op;
        let at = self.strip.pending.iter().position(|p| &p.place == place).unwrap_or(self.strip.pending.len());
        self.strip.pending.insert(
            at,
            Pending { id, place: place.clone(), op: Op::Begin(tabs), sent: false, failed: false, held_by: None },
        );
    }
}

/// The terminals of `s` that are still there.
fn listed_terminals(s: &SessionView) -> BTreeSet<TerminalId> {
    s.terminals.iter().filter(|t| t.state != TerminalState::Lost).map(|t| t.id.clone()).collect()
}
