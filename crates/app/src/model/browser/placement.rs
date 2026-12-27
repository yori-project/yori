//! Pure tree overlay for placing device-local Browser panes beside terminals
//! without mutating daemon `Structure` or solo `CNode` trees.

use super::super::layout::{Axis, Node, PaneId};
use super::{BrowserId, BrowserPane, BrowserPlace};

/// One split-beside browser overlay to inject into a tab's terminal tree.
#[derive(Debug, Clone, Copy)]
pub struct BesideOverlay {
    /// Browser id.
    pub id: BrowserId,
    /// Browser pane id.
    pub pane: PaneId,
    /// Existing pane to split beside.
    pub anchor: PaneId,
    /// Split axis.
    pub axis: Axis,
    /// First part's ratio.
    pub ratio: f32,
}

/// Overlay `splits` into `root`, returning the resulting `Node` and which
/// browser panes were placed into this tree.
pub fn overlay_into_node(mut root: Node, splits: &[BesideOverlay]) -> (Node, Vec<BrowserId>) {
    let mut placed = Vec::new();
    let mut progress = true;
    while progress {
        progress = false;
        for s in splits {
            if placed.contains(&s.id) {
                continue;
            }
            if insert_beside(&mut root, s.anchor, s.axis, s.ratio, s.pane) {
                placed.push(s.id);
                progress = true;
            }
        }
    }
    (root, placed)
}

fn insert_beside(node: &mut Node, anchor: PaneId, axis: Axis, ratio: f32, browser: PaneId) -> bool {
    match node {
        Node::Pane(p) if *p == anchor => {
            *node = Node::Split {
                axis,
                ratio: ratio.clamp(0.15, 0.85),
                first: Box::new(Node::Pane(anchor)),
                second: Box::new(Node::Pane(browser)),
            };
            true
        }
        Node::Pane(_) => false,
        Node::Split { first, second, .. } => {
            insert_beside(first, anchor, axis, ratio, browser) || insert_beside(second, anchor, axis, ratio, browser)
        }
    }
}

/// If the divider at `path` in `root` is owned by a `BrowserPlace::Beside`
/// overlay, return that browser's [`PaneId`].
pub fn divider_browser(root: &Node, path: &[bool], browsers: &[&BrowserPane]) -> Option<PaneId> {
    let mut cur = root;
    for &side in path {
        match cur {
            Node::Split { first, second, .. } => cur = if side { second } else { first },
            Node::Pane(_) => return None,
        }
    }
    let Node::Split { second, .. } = cur else { return None };
    let Node::Pane(pane) = second.as_ref() else { return None };
    browsers.iter().find(|b| b.pane == *pane && matches!(b.place, BrowserPlace::Beside { .. })).map(|b| b.pane)
}
