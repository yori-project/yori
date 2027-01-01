//! Yori's own tree the other way round, which no window shows: it is how the
//! tests know that a block draws and answers wherever it is.

use super::{Holds, LookNumbers, Node, Side, Sides};
use crate::model::layouts::yoris_tree;

/// The sidebar at the right, and the agents over the machines.
pub fn mirrored(look: &LookNumbers) -> Node {
    let flip = |sides: Sides| Sides { left: sides.right, right: sides.left, ..sides };
    let mut window = yoris_tree(look);
    let Holds::Row(nodes) = &mut window.holds else { unreachable!("the window is a row") };
    nodes.reverse();
    for node in nodes.iter_mut() {
        node.inset = flip(node.inset);
    }
    let sidebar = &mut nodes[1];
    sidebar.folded.inset = flip(sidebar.folded.inset);
    sidebar.draws.edge = Some(Side::Left);
    let Holds::Column(lists) = &mut sidebar.holds else { unreachable!("the sidebar is a column") };
    let [machines, agents, _] = lists.as_mut_slice() else { unreachable!("two lists and the account") };
    std::mem::swap(&mut machines.gap, &mut agents.gap);
    lists.swap(0, 1);
    window
}
