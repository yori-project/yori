//! Showing a machine, a pin or a section in the lists that have it, and
//! scrolling a list's rows.

use super::super::files as f;
use super::super::machines::MachineId;
use super::super::sidebar::{self, ListRows, Row, Rows};
use super::Workspace;
use crate::model::blocks::{Block, Holds, Node, NodeId, Place, Places};
use crate::model::layout_card::Asked;
use crate::model::sidebar::Section;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use yori_client::PinId;

/// The lists with a machine's row in them.
const WITH_MACHINES: &[Block] = &[Block::Machines, Block::Files];

/// A list as it scrolls, or would were it unfolded.
pub(super) struct ScrolledList {
    pub(super) id: NodeId,
    pub(super) rows: Rc<Rows>,
    /// How much of their height is in view.
    pub(super) view: f32,
    /// How far they scroll.
    most: f32,
}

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
        let Some(found) = self.scrolled_list(&list) else { return };
        if let Some(y) = sidebar::scroll_to(&found.rows.placed, id) {
            self.win_mut().scroll_to(list, y.min(found.most));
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
        let found = self.scrolled_lists(&self.list_ids(WITH_MACHINES)).into_iter().find_map(|list| {
            let row = list.rows.placed.iter().find(|placed| is_it(&placed.row))?;
            Some((list.id, row.y.min(list.most)))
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
        let Some(found) = self.scrolled_list(&list) else { return };
        if let Some(r) = found.rows.placed.iter().find(|r| matches!(&r.row, Row::Section(s) if *s == section)) {
            self.win_mut().scroll_to(list, r.y.min(found.most));
            self.win_mut().sidebar_anchor = None;
        }
    }

    /// Scroll the list `list` by `dy` logical pixels (down is positive),
    /// within its rows.
    pub fn scroll_list(&mut self, list: &NodeId, dy: f32) {
        let Some(found) = self.scrolled_list(list) else { return };
        let scroll = self.win().scroll_of(list) + dy;
        self.win_mut().scroll_to(list.clone(), scroll.clamp(0.0, found.most));
        if self.list_ids(WITH_MACHINES).contains(list) {
            self.win_mut().sidebar_anchor = None;
        }
    }

    fn scrolled_list(&self, list: &NodeId) -> Option<ScrolledList> {
        self.scrolled_lists(std::slice::from_ref(list)).pop()
    }

    /// Those of `lists` the current window has room for, for one arrangement
    /// of it, and one more where any is folded: those as if all were unfolded.
    pub(super) fn scrolled_lists(&self, lists: &[NodeId]) -> Vec<ScrolledList> {
        let rows = ListRows::of(self);
        let places = rows.places();
        let shown = by_name(&places);
        let is_folded = |id: &&NodeId| shown.get(id).is_some_and(|place| place.folded);
        let folded: HashSet<&NodeId> = lists.iter().filter(is_folded).collect();
        let unfolded = if folded.is_empty() { Places::default() } else { self.places_unfolded(&rows, &folded) };
        let opened = by_name(&unfolded);
        let scrolled = |id: &NodeId| {
            let (places, by_name) = if folded.contains(id) { (&unfolded, &opened) } else { (&places, &shown) };
            self.scrolled(&rows, places, by_name.get(id)?)
        };
        lists.iter().filter_map(scrolled).collect()
    }

    fn scrolled(&self, rows: &ListRows, places: &Places, list: &Place) -> Option<ScrolledList> {
        let block = list.block?;
        let rows = rows.get(block, &list.draws);
        let view = list.spot.map_or(0.0, |spot| places.list_view(list, spot).h);
        let fields = if WITH_MACHINES.contains(&block) { self.win().sidebar_fields } else { 0.0 };
        let most = (rows.height + fields - view).max(0.0);
        Some(ScrolledList { id: list.id.clone(), rows, view, most })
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

fn by_name(places: &Places) -> HashMap<&NodeId, &Place> {
    places.drawn.iter().map(|place| (&place.id, place)).collect()
}
