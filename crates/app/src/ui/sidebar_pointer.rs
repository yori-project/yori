//! What the pointer does over the sidebar where it was last drawn: the wheel
//! and the column's edge. Free of the app and its window, so a test asks the
//! same of a sidebar anywhere.

use crate::model::blocks::{self, NodeId, Places};
use crate::model::workspace::Workspace;

/// Below this, dragging the sidebar's edge folds it to the rail.
const SNAP_TO_RAIL: f32 = 160.0;

/// Whether `at` is over the sidebar, open: the rail has nothing to scroll
/// and takes no files.
pub(super) fn over_open_sidebar(places: &Places, at: (f32, f32)) -> bool {
    places.get(blocks::SIDEBAR).is_some_and(|sidebar| !sidebar.folded) && places.over(blocks::SIDEBAR, at)
}

/// The wheel turned by `by` logical pixels (down is positive) at `at`: the
/// list there scrolls, and over the sidebar's own parts the one nearest.
/// Whether it was the sidebar's.
pub(super) fn wheel(w: &mut Workspace, places: &Places, at: (f32, f32), by: f32) -> bool {
    if !over_open_sidebar(places, at) {
        return false;
    }
    if let Some(list) = list_at(places, at.1) {
        w.scroll_list(list, by);
    }
    true
}

/// The last of the sidebar's lists that starts at `y` or above, else the
/// first: the logo's band is the first's, the note and the account the
/// last's.
fn list_at(places: &Places, y: f32) -> Option<NodeId> {
    let mut lists: Vec<_> =
        [blocks::MACHINES, blocks::AGENTS].into_iter().filter_map(|id| Some((id, places.spot(id)?.slot))).collect();
    lists.sort_by(|(_, a), (_, b)| a.y.total_cmp(&b.y));
    let started = lists.iter().rfind(|(_, slot)| slot.h > 0.0 && slot.y <= y);
    started.or(lists.first()).map(|(id, _)| *id)
}

/// The sidebar's edge, held, is at `x`: that far from its outer side.
/// Folded, it opens; the width is the person's, which a narrow window shows
/// narrower.
pub(super) fn edge_dragged(w: &mut Workspace, places: &Places, x: f32) {
    let Some(width) = places.width_at(blocks::SIDEBAR, x) else { return };
    let folded = w.sidebar_shown().width().is_none();
    match (width < SNAP_TO_RAIL, folded) {
        (true, true) => return,
        (true, false) => return w.close_sidebar(),
        (false, true) => w.open_sidebar(),
        (false, false) => {}
    }
    w.set_sidebar_width(width);
}

#[cfg(test)]
mod tests;
