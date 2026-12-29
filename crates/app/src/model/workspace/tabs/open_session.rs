//! Opening a session's tabs here, or its terminals side by side when it has
//! none.

use super::super::super::layout::{Axis, Node, PaneId};
use super::super::super::machines::{MachineId, Place};
use super::super::super::structure::{self as st, Op, SNode, STab};
use super::super::Workspace;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::layout_card::Asked;
use crate::model::machines::SessionView;
use yori_client::{Axis as SAxis, PaneId as SPaneId, Role, TabId as STabId, TerminalId, TerminalState};

impl Workspace {
    /// Go to the tab showing `session`, or open its terminals in a tab of
    /// its own, side by side (a session with no structure gets one
    /// tab the first time it's opened).
    pub(in super::super) fn open_session(&mut self, id: &str, machine: Option<&MachineId>) -> Result<(), Said> {
        self.place_for(Asked::terminal())?;
        if let Some(why) = machine.and_then(|machine| self.cant_open_on(machine, id)) {
            return Err(why);
        }
        let (machine, session) = self.find_session(id, machine)?;
        let place = Place::new(machine, session.id.clone());
        if self.strip.hidden.remove(&place) {
            self.rebuild();
            self.layout_changed = true;
        }
        if let Some(tab) = self.layout.tabs().iter().find(|t| self.place_of_tab(t.id) == Some(&place)).map(|t| t.id) {
            self.layout.show(tab);
            self.relayout();
            self.layout_changed = true;
            return Ok(());
        }
        self.room_for_a_tab()?;
        // A Viewer can't give it its first tab: its terminals side by side,
        // read-only, here only; nor can an Editor of a shared session
        // whose first tabs come from an Owner's device.
        let waits_for_owner = session.shared && self.role(&place) != Role::Owner;
        if session.structure.tabs.is_empty()
            && self.machine_keeps(&place)
            && (self.role(&place) == Role::Viewer || waits_for_owner)
        {
            self.reachable(&place.machine)?;
            self.strip.viewing.insert(place.clone());
            self.rebuild();
            if let Some(tab) = self.layout.tabs().iter().find(|t| self.place_of_tab(t.id) == Some(&place)).map(|t| t.id)
            {
                self.layout.show(tab);
                self.relayout();
            }
            self.layout_changed = true;
            return Ok(());
        }
        self.editable(&place)?;
        let Some(tab) = self.side_by_side(&session) else {
            return Err(refusals::nothing_to_open(Theirs::name(&session.name)).into());
        };
        let first_pane = tab.root.panes()[0].0;
        let (tab, root) = (tab.id, tab.root);
        self.push_op(place.clone(), Op::Begin(vec![STab { id: tab, root }]));
        self.show_key(&place, tab);
        if let Some(app) = self.strip.pane_ids.get(&(place, first_pane)).copied() {
            self.layout.focus(app);
        }
        Ok(())
    }

    /// Why nothing opens for the session `id` on `machine`: the machine is
    /// forgotten, or not reached yet (a shared row clicked before it has
    /// listed), which is said rather than that it has no such session.
    fn cant_open_on(&self, machine: &MachineId, id: &str) -> Option<Said> {
        let is_listed = || self.sessions_of(machine).iter().any(|s| s.id.as_str() == id);
        self.removed(machine).or_else(|| if is_listed() { None } else { self.refused_on(machine) })
    }

    /// Give `terminal` a tab of its own in `session` when it is listed there
    /// without a pane yet (for instance a helper terminal).
    pub(in super::super) fn open_terminal_tab(
        &mut self,
        machine: &MachineId,
        session: &str,
        terminal: &str,
    ) -> Result<(), Said> {
        let (machine, session) = self.find_session(session, Some(machine))?;
        let Some(found) = session
            .terminals
            .iter()
            .find(|t| t.id.as_str() == terminal && t.state != TerminalState::Lost)
            .map(|t| t.id.clone())
        else {
            return Ok(());
        };
        let place = Place::new(machine, session.id);
        self.room_for_a_tab()?;
        self.editable(&place)?;
        let (tab, pane) = (STabId::fresh(), SPaneId::fresh());
        self.push_op(place.clone(), Op::AddTab { tab, pane, terminal: Some(found), before: None });
        self.show_key(&place, tab);
        Ok(())
    }

    /// One tab of `session`'s terminals side by side, as many as fit, with
    /// fresh ids: what a session with no tabs gets when it's first opened, and
    /// a solo session this strip showed with no layout of its own.
    /// Exited ones too: each shows its last screen, read-only, until its pane
    /// is closed, which removes it. Helpers are in no tab until someone opens
    /// one, unless the session has nothing else.
    pub(super) fn side_by_side(&self, session: &SessionView) -> Option<STab> {
        let shown = |helpers: bool| -> Vec<TerminalId> {
            let open = |t: &&yori_client::Terminal| t.state != TerminalState::Lost && (helpers || t.parent.is_none());
            session.terminals.iter().filter(open).map(|t| t.id.clone()).collect()
        };
        let mut terminals = shown(false);
        if terminals.is_empty() {
            terminals = shown(true);
        }
        let first = terminals.first()?;
        let tab = STabId::fresh();
        let first_pane = SPaneId::fresh();
        let mut root = SNode::pane(first_pane, Some(first.clone()));
        let mut last = first_pane;
        for t in terminals.iter().skip(1) {
            let new = SPaneId::fresh();
            let mut trial = vec![STab { id: tab, root: root.clone() }];
            let op = Op::Split {
                pane: last,
                axis: SAxis::Right,
                split: yori_client::SplitId::fresh(),
                new,
                terminal: Some(t.clone()),
            };
            st::apply(&mut trial, &op);
            let fits = {
                let mut seen = 0u64;
                self.fits(&shape(&trial[0].root, &mut seen))
            };
            if !fits {
                break;
            }
            root = trial.remove(0).root;
            last = new;
        }
        Some(STab { id: tab, root })
    }
}

/// The window's shape of `node`, with throwaway pane ids, to see whether
/// it fits.
pub(super) fn shape(node: &SNode, n: &mut u64) -> Node {
    match node {
        SNode::Pane { .. } => {
            *n += 1;
            Node::Pane(PaneId(u64::MAX - *n))
        }
        SNode::Split { axis, ratio, first, second, .. } => Node::Split {
            axis: if *axis == SAxis::Down { Axis::Down } else { Axis::Right },
            ratio: ratio.share(),
            first: Box::new(shape(first, n)),
            second: Box::new(shape(second, n)),
        },
    }
}
