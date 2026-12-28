//! Yori's own tree: the sidebar beside the tabs, the panes under them, and
//! the chat, helper shells and extension at the panes' right.

use super::{Block, Draws, Folded, HeadPiece, Holds, Length, Node, Side, Sides, WithoutRoom};
use crate::model::settings_width::NARROW_PANE_LEAST;
use crate::model::sidebar::{FOOTER, SECTION_GAP};

/// The sidebar's width range.
pub const SIDEBAR_MIN: f32 = 200.0;
/// See [`SIDEBAR_MIN`].
pub const SIDEBAR_MAX: f32 = 400.0;
/// The sidebar's width at first.
pub const SIDEBAR_DEFAULT: f32 = 260.0;
/// The rail's chips' width.
pub const RAIL_CONTENT: f32 = 36.0;
/// How far the sidebar's card and the rail's chips stop short of the
/// sidebar's edge, so its drag handle sits in the gap beside them.
const SHORT_OF_EDGE: f32 = 4.0;
/// The chat's and the shells' width.
const SIDE_PANEL: f32 = 360.0;
/// What the panes keep beside the chat or the shells.
const PANES_LEAST: f32 = 360.0;
/// The extension's width, the gap before it included.
pub const EXTENSION_WIDTH: f32 = 394.0;
/// What the panes keep beside the extension, which covers them otherwise.
const PANES_BESIDE_EXTENSION: f32 = 290.0;
/// The least of the sidebar's height the agents keep.
const AGENTS_SHARE: f32 = 0.4;

/// The look's numbers the tree needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookNumbers {
    /// Between the cards, and from the window's edges to them.
    pub inset: f32,
    /// Between panes, and what is beside them.
    pub gap: f32,
    /// The tab strip's height.
    pub strip: f32,
}

impl Default for LookNumbers {
    /// As the shipped themes.
    fn default() -> LookNumbers {
        LookNumbers { inset: 10.0, gap: 10.0, strip: 36.0 }
    }
}

/// Yori's tree in a look of `look`. The sidebar claims its room first, then
/// the extension, the chat and the shells.
pub fn yori(look: &LookNumbers) -> Node {
    let LookNumbers { inset, .. } = *look;
    // One inset from the sidebar's card, which stops short of its edge.
    let beside_card = inset - SHORT_OF_EDGE;
    let main = Node {
        least: beside_card + inset + NARROW_PANE_LEAST,
        inset: Sides { left: beside_card, top: inset, right: inset, bottom: inset },
        ..Node::new("main", Holds::Column(vec![tabs(look), beside(look)]))
    };
    Node::new("window", Holds::Row(vec![sidebar(look), main]))
}

fn sidebar(look: &LookNumbers) -> Node {
    let LookNumbers { inset, strip, .. } = *look;
    // The chips one inset from the window's side, as the card, and never
    // nearer than its edge is to them.
    let chips_from = inset.max(SHORT_OF_EDGE);
    let rail = Folded {
        size: chips_from + RAIL_CONTENT + SHORT_OF_EDGE,
        // Level with the panes.
        inset: Sides { left: chips_from, top: inset + strip + inset, right: SHORT_OF_EDGE, bottom: inset },
    };
    let head = vec![HeadPiece::Logo, HeadPiece::Collapse];
    Node {
        size: Length::Fixed(SIDEBAR_DEFAULT),
        least: SIDEBAR_MIN,
        most: SIDEBAR_MAX,
        without_room: WithoutRoom::Fold,
        folded: rail,
        inset: Sides { left: inset, top: inset, right: SHORT_OF_EDGE, bottom: inset },
        draws: Draws { card: true, head, edge: Some(Side::Right), ..Draws::default() },
        ..Node::new("sidebar", Holds::Column(vec![block(Block::Machines), agents(), account()]))
    }
}

fn agents() -> Node {
    Node { gap: SECTION_GAP, size: Length::Content { share: AGENTS_SHARE }, ..block(Block::Agents) }
}

fn account() -> Node {
    fixed(Block::Account, FOOTER)
}

fn tabs(look: &LookNumbers) -> Node {
    fixed(Block::Tabs, look.strip)
}

/// The panes, and what opens beside them.
fn beside(look: &LookNumbers) -> Node {
    let gap = look.gap;
    let extension = Node {
        without_room: WithoutRoom::Cover { under: EXTENSION_WIDTH + PANES_BESIDE_EXTENSION },
        gap,
        ..fixed(Block::Extension, EXTENSION_WIDTH - gap)
    };
    let closing = |block, claim| Node { claim, gap, without_room: WithoutRoom::Close, ..fixed(block, SIDE_PANEL) };
    let panes = Node { least: PANES_LEAST, ..block(Block::Panes) };
    let nodes = vec![panes, closing(Block::Chat, 1), closing(Block::Shells, 2), extension];
    Node { gap: look.inset, ..Node::new("beside", Holds::Row(nodes)) }
}

/// A block of one length, whatever its siblings are.
fn fixed(what: Block, len: f32) -> Node {
    Node { size: Length::Fixed(len), least: len, ..block(what) }
}

/// A block called by its kind.
fn block(block: Block) -> Node {
    Node::new(block.as_str(), Holds::Block(block))
}

/// [`yori`] the other way round: the sidebar at the right, and the agents
/// over the machines. No window shows it: it is how the tests know that a
/// block draws and answers wherever it is.
#[cfg(test)]
pub fn mirrored(look: &LookNumbers) -> Node {
    let flip = |sides: Sides| Sides { left: sides.right, right: sides.left, ..sides };
    let Holds::Row(mut nodes) = yori(look).holds else { unreachable!("the window is a row") };
    nodes.reverse();
    for node in &mut nodes {
        node.inset = flip(node.inset);
    }
    let sidebar = &mut nodes[1];
    sidebar.folded.inset = flip(sidebar.folded.inset);
    sidebar.draws.edge = Some(Side::Left);
    let machines = Node { gap: SECTION_GAP, ..block(Block::Machines) };
    sidebar.holds = Holds::Column(vec![Node { gap: 0.0, ..agents() }, machines, account()]);
    Node::new("window", Holds::Row(nodes))
}
