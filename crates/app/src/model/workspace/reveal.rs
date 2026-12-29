//! Showing a machine, a pin or a section in the lists that have it, and
//! scrolling a list's rows.

use super::super::files as f;
use super::super::machines::MachineId;
use super::super::sidebar::{self, Row};
use super::Workspace;
use crate::model::blocks::{Block, Holds, Node, NodeId};
use crate::model::layout_card::Asked;
use crate::model::sidebar::Section;
use yori_client::PinId;

/// The lists with a machine's row in them.
const WITH_MACHINES: &[Block] = &[Block::Machines, Block::Files];

impl Workspace {
    /// Show machine `id` in the first list of machines: unfolded, scrolled so
    /// its row is at the top, expanded.
    pub fn reveal_machine(&mut self, id: &MachineId) {
        let list = self.bring_out(WITH_MACHINES);
        if self.machines.collapsed.remove(id) {
            self.keep_machines();
            self.layout_changed = true;
        }
        let Some(list) = list else { return };
        let (rows, most) = self.rows_of(&list);
        if let Some(y) = sidebar::scroll_to(&rows, id) {
            self.win_mut().scroll_to(list, y.min(most));
            self.win_mut().sidebar_anchor = None;
        }
    }

    /// Show `machine`'s pin `pin` in the first list that has pins: unfolded,
    /// its machine and its group unfolded (as their own clicks would), and its
    /// row kept at the top of the rows until the person scrolls them.
    pub(super) fn reveal_pin(&mut self, machine: &MachineId, pin: PinId) {
        self.bring_out(WITH_MACHINES);
        if self.machines.collapsed.remove(machine) {
            self.keep_machines();
            self.layout_changed = true;
        }
        let shown = self.shown_pins(machine);
        if let Some(group) = f::group_of(&shown, pin)
            && self.files.collapsed.remove(&(machine.clone(), group.id))
        {
            self.layout_changed = true;
        }
        self.win_mut().sidebar_anchor = Some((machine.clone(), pin));
        self.settle_sidebar_anchor();
    }

    /// The rows are laid out again: a pin kept at the top of the rows
    /// (Jump anywhere's) is scrolled to where its row is now, within the
    /// rows; once its row isn't drawn, it is let go.
    pub fn settle_sidebar_anchor(&mut self) {
        let Some((machine, pin)) = self.win().sidebar_anchor.clone() else { return };
        let is_it = |row: &Row| matches!(row, Row::Pin { machine: m, pin: p, .. } if *m == machine && *p == pin);
        let found = self.list_ids(WITH_MACHINES).into_iter().find_map(|list| {
            let (rows, most) = self.rows_of(&list);
            let row = rows.iter().find(|placed| is_it(&placed.row))?;
            Some((list, row.y.min(most)))
        });
        match found {
            Some((list, scroll)) => self.win_mut().scroll_to(list, scroll),
            None => self.win_mut().sidebar_anchor = None,
        }
    }

    /// Show `section`: the list that has it unfolded, scrolled to it (the
    /// rail's icons).
    pub fn reveal_section(&mut self, section: Section) {
        if section == Section::Agents {
            if let Some(list) = self.bring_out(&[Block::Agents]) {
                self.win_mut().scroll_to(list, 0.0);
            }
            return;
        }
        let Some(list) = self.bring_out(&[Block::Machines]) else { return };
        let (rows, most) = self.rows_of(&list);
        if let Some(r) = rows.iter().find(|r| matches!(&r.row, Row::Section(s) if *s == section)) {
            self.win_mut().scroll_to(list, r.y.min(most));
            self.win_mut().sidebar_anchor = None;
        }
    }

    /// Scroll the list `list` by `dy` logical pixels (down is positive),
    /// within its rows.
    pub fn scroll_list(&mut self, list: &NodeId, dy: f32) {
        let (_, most) = self.rows_of(list);
        let scroll = self.win().scroll_of(list) + dy;
        self.win_mut().scroll_to(list.clone(), scroll.clamp(0.0, most));
        if self.list_ids(WITH_MACHINES).contains(list) {
            self.win_mut().sidebar_anchor = None;
        }
    }

    /// The rows of the list `list`, and how far they scroll: as it opens
    /// while it is folded.
    pub(super) fn rows_of(&self, list: &NodeId) -> (Vec<sidebar::Placed>, f32) {
        let tree = self.tree();
        let found = tree.walk().find(|node| node.id == *list);
        let Some((node, block)) = found.and_then(|node| Some((node, node.block()?))) else { return (Vec::new(), 0.0) };
        let (rows, total) = sidebar::list_rows(self, block, &node.draws);
        let view = self.rows_view(list);
        let fields = if WITH_MACHINES.contains(&block) { self.win().sidebar_fields } else { 0.0 };
        (rows, (total + fields - view).max(0.0))
    }

    /// How high the rows of the list `list` are in view, unfolded.
    pub(super) fn rows_view(&self, list: &NodeId) -> f32 {
        let places = self.places_unfolded(list.as_str());
        let view = places.get(list).and_then(|place| Some(places.list_view(place, place.spot?)));
        view.map_or(0.0, |view| view.h)
    }

    /// The nodes of the current window that are one of `lists`, those in view
    /// first.
    pub(super) fn list_ids(&self, lists: &[Block]) -> Vec<NodeId> {
        let places = self.outside();
        let (open, rest): (Vec<_>, Vec<_>) = places
            .drawn
            .iter()
            .filter(|place| place.block.is_some_and(|block| lists.contains(&block)))
            .partition(|place| place.open().is_some());
        open.into_iter().chain(rest).map(|place| place.id.clone()).collect()
    }

    /// Unfold the first of `lists`, and turn to it what it is stacked in: its
    /// node, if the window's layout has one that isn't hidden.
    fn bring_out(&mut self, lists: &[Block]) -> Option<NodeId> {
        let Some(list) = self.list_ids(lists).into_iter().next() else {
            let _ = self.place_for(Asked::machine());
            return None;
        };
        let tree = self.tree();
        let path: Vec<&Node> = tree.path_to(&|node| node.id == list);
        for (at, node) in path.iter().enumerate() {
            // Asked again for each: what is in a folded node is folded too.
            if self.outside().get(&node.id).is_some_and(|place| place.folded) {
                self.unfold(&node.id);
            }
            if let (Holds::Stack(_), Some(shown)) = (&node.holds, path.get(at + 1)) {
                self.win_mut().turn(node.id.clone(), shown.id.clone());
            }
        }
        Some(list)
    }
}
