//! Drawing an edit over a session's tabs as the daemon would apply it.

use super::snode::{Splitting, raw};
use super::{Op, SNode, STab, Side};
use yori_client::{Axis, PaneId, Ratio, SplitId, TabId, TerminalId};

/// Draw `op` over `tabs` as the daemon would apply it: whether it applied.
/// One that doesn't fit (its pane gone, its id taken: the daemon already
/// has it, or would refuse it) changes nothing.
pub fn apply(tabs: &mut Vec<STab>, op: &Op) -> bool {
    match op {
        Op::Begin(new) => begin(tabs, new),
        Op::AddTab { tab, pane, terminal, before } => add_tab(tabs, *tab, *pane, terminal, *before),
        Op::CloseTab(tab) => close_tab(tabs, *tab),
        Op::MoveTab { tab, before } => move_tab(tabs, *tab, *before),
        Op::Split { pane, axis, split, new, terminal } => {
            split_pane(tabs, &Splitting { pane: *pane, axis: *axis, split: *split, new: *new, terminal })
        }
        Op::ClosePane(pane) => close_pane(tabs, *pane),
        Op::SetRatio { split, ratio } => tabs.iter_mut().any(|t| t.root.set_ratio(*split, *ratio)),
        Op::ToTab { pane, tab, before } => to_tab(tabs, *pane, *tab, *before),
        Op::MovePane { pane, onto, side, split } => move_pane(tabs, *pane, *onto, *side, *split),
    }
}

/// Whether id `id` is used anywhere in `tabs`.
fn taken(tabs: &[STab], id: u64) -> bool {
    tabs.iter().any(|t| raw(t.id) == id || t.root.uses(id))
}

/// Where tab `before` is, else the end.
fn place_of(tabs: &[STab], before: Option<TabId>) -> usize {
    before.and_then(|b| tabs.iter().position(|t| t.id == b)).unwrap_or(tabs.len())
}

/// A session with no tabs given `new`.
fn begin(tabs: &mut Vec<STab>, new: &[STab]) -> bool {
    if !tabs.is_empty() || new.is_empty() {
        return false;
    }
    tabs.extend(new.iter().cloned());
    true
}

/// A new tab `tab` of one pane, `pane` showing `terminal`, before `before`.
fn add_tab(
    tabs: &mut Vec<STab>,
    tab: TabId,
    pane: PaneId,
    terminal: &Option<TerminalId>,
    before: Option<TabId>,
) -> bool {
    if taken(tabs, raw(tab)) || taken(tabs, raw(pane)) {
        return false;
    }
    let at = place_of(tabs, before);
    tabs.insert(at, STab { id: tab, root: SNode::pane(pane, terminal.clone()) });
    true
}

/// Tab `tab` closed with its panes.
fn close_tab(tabs: &mut Vec<STab>, tab: TabId) -> bool {
    let before = tabs.len();
    tabs.retain(|t| t.id != tab);
    tabs.len() != before
}

/// Tab `tab` moved before `before`.
fn move_tab(tabs: &mut Vec<STab>, tab: TabId, before: Option<TabId>) -> bool {
    let Some(from) = tabs.iter().position(|t| t.id == tab) else { return false };
    if before == Some(tab) {
        return false;
    }
    let moving = tabs.remove(from);
    let at = place_of(tabs, before);
    tabs.insert(at, moving);
    true
}

/// A pane split, its new split's and new pane's ids not taken.
fn split_pane(tabs: &mut [STab], s: &Splitting) -> bool {
    if taken(tabs, raw(s.split)) || taken(tabs, raw(s.new)) {
        return false;
    }
    tabs.iter_mut().any(|t| t.root.split_pane(s))
}

/// Pane `pane` closed: its tab with it when it was the tab's last.
fn close_pane(tabs: &mut Vec<STab>, pane: PaneId) -> bool {
    let Some(i) = tabs.iter().position(|t| t.root.contains(pane)) else { return false };
    let tab = tabs.remove(i);
    if let Some(root) = tab.root.without(pane) {
        tabs.insert(i, STab { id: tab.id, root });
    }
    true
}

/// Pane `pane` out of its split into a new tab `tab` of its own, before
/// `before`.
fn to_tab(tabs: &mut Vec<STab>, pane: PaneId, tab: TabId, before: Option<TabId>) -> bool {
    if taken(tabs, raw(tab)) || before == Some(tab) {
        return false;
    }
    let Some(i) = tabs.iter().position(|t| t.root.contains(pane)) else { return false };
    let Some(terminal) = tabs[i].root.terminal_of(pane) else { return false };
    // A tab's only pane has nothing to leave: its tab moves instead.
    let Some(rest) = tabs[i].root.clone().without(pane) else { return false };
    tabs[i].root = rest;
    let at = place_of(tabs, before);
    tabs.insert(at, STab { id: tab, root: SNode::pane(pane, terminal) });
    true
}

/// Pane `pane` dropped onto pane `onto` of its tab, on `side`: beside it
/// with a new split `split`, or swapped with it.
fn move_pane(tabs: &mut [STab], pane: PaneId, onto: PaneId, side: Side, split: SplitId) -> bool {
    if pane == onto {
        return false;
    }
    let Some(t) = tabs.iter_mut().find(|t| t.root.contains(pane)) else { return false };
    if !t.root.contains(onto) {
        return false;
    }
    let Some(terminal) = t.root.terminal_of(pane) else { return false };
    let (axis, first) = match side {
        Side::Swap => return swap_panes(&mut t.root, pane, &terminal, onto),
        Side::Left => (Axis::Right, true),
        Side::Right => (Axis::Right, false),
        Side::Up => (Axis::Down, true),
        Side::Down => (Axis::Down, false),
    };
    let dropped = Dropped { pane, terminal, onto, split, axis, first };
    drop_beside(&mut t.root, dropped)
}

/// A pane dropped beside another of its tab.
struct Dropped {
    /// The pane moved.
    pane: PaneId,
    /// What it shows, once started.
    terminal: Option<TerminalId>,
    /// The pane it is dropped on.
    onto: PaneId,
    /// The new split of the two.
    split: SplitId,
    /// Which way they are split.
    axis: Axis,
    /// The moved pane is the split's first part.
    first: bool,
}

/// Pane `pane` (showing `terminal`) where `onto` is, and `onto` where
/// `pane` was.
fn swap_panes(root: &mut SNode, pane: PaneId, terminal: &Option<TerminalId>, onto: PaneId) -> bool {
    let Some(other) = root.terminal_of(onto) else { return false };
    root.swap(pane, terminal, onto, &other);
    true
}

/// The pane moved out of its place, and split with the pane it was
/// dropped on, its new split's id not taken.
fn drop_beside(root: &mut SNode, d: Dropped) -> bool {
    if root.uses(raw(d.split)) {
        return false;
    }
    let Some(rest) = root.clone().without(d.pane) else { return false };
    let Some(target) = rest.find(d.onto).cloned() else { return false };
    let moved = Box::new(SNode::pane(d.pane, d.terminal));
    let (a, b) = if d.first { (moved, Box::new(target)) } else { (Box::new(target), moved) };
    let mut rest = rest;
    rest.replace_pane(d.onto, SNode::Split { id: d.split, axis: d.axis, ratio: Ratio::EVEN, first: a, second: b });
    *root = rest;
    true
}
