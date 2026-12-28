//! What the pointer does over the lists where they were last drawn, and over
//! the side of a node that sizes it: the wheel and the drag. Free of the app
//! and its window, so a test asks the same of a list anywhere.

use crate::model::blocks::{Block, NodeId, Place, Places};
use crate::model::workspace::Workspace;

/// The lists' part of the window at `at`, open: the whole card where they are
/// on one, or a list alone. What is folded has nothing to scroll and takes no
/// files.
fn lists_at(places: &Places, at: (f32, f32)) -> Option<&Place> {
    let place = places.at(at).filter(|place| !place.folded)?;
    let card = places.around(place).find(|around| around.draws.card || !around.draws.head.is_empty());
    card.or(Some(place).filter(|place| place.block.is_some_and(Block::is_list)))
}

/// Whether `at` is over a list or the card it is on.
pub(super) fn over_lists(places: &Places, at: (f32, f32)) -> bool {
    lists_at(places, at).is_some()
}

/// The wheel turned by `by` logical pixels (down is positive) at `at`: the
/// list there scrolls, and over the parts of its card that are no list the
/// one nearest. Whether it was the lists'.
pub(super) fn wheel(w: &mut Workspace, places: &Places, at: (f32, f32), by: f32) -> bool {
    let Some(over) = lists_at(places, at) else { return false };
    let list = places.at(at).filter(|place| place.block.is_some_and(Block::is_list));
    if let Some(list) = list.or_else(|| nearest_list(places, over, at.1)) {
        w.scroll_list(&list.id, by);
    }
    true
}

/// The last of `card`'s lists that starts at `y` or above, else the first:
/// the head is the first's, the note and the account the last's.
fn nearest_list<'a>(places: &'a Places, card: &Place, y: f32) -> Option<&'a Place> {
    let mut lists: Vec<_> = places
        .drawn
        .iter()
        .filter(|place| place.block.is_some_and(Block::is_list) && places.is_in(place, card))
        .filter_map(|place| Some((place, place.open()?.slot)))
        .collect();
    lists.sort_by(|(_, a), (_, b)| a.y.total_cmp(&b.y));
    let started = lists.iter().rfind(|(_, slot)| slot.h > 0.0 && slot.y <= y);
    started.or(lists.first()).map(|(place, _)| *place)
}

/// The side of `node` that sizes it, held, is at `at`: that far from the side
/// across. The length is the person's, which a narrow window shows shorter.
pub(super) fn edge_dragged(w: &mut Workspace, places: &Places, node: &NodeId, at: (f32, f32)) {
    if let Some(length) = places.get(node).and_then(|place| place.length_at(at)) {
        w.drag_node(node, length);
    }
}

#[cfg(test)]
mod tests;
