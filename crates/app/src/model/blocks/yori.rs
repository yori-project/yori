//! Yori's own tree: the sidebar beside the tabs, the panes under them, and
//! the chat, helper shells and extension at the panes' right.

use super::{Block, Folded, Holds, Length, Node, NodeId, Sides, WithoutRoom};
use crate::model::settings_width::NARROW_PANE_LEAST;
use crate::model::sidebar::{FOOTER, SECTION_GAP};

/// The window.
const WINDOW: NodeId = NodeId("window");
/// The column of the machines, the agents and the account.
pub const SIDEBAR: NodeId = NodeId("sidebar");
/// The machines' rows.
pub const MACHINES: NodeId = NodeId("machines");
/// The agents' rows.
pub const AGENTS: NodeId = NodeId("agents");
/// The account, at the sidebar's foot.
const ACCOUNT: NodeId = NodeId("account");
/// The tabs over the panes and what is beside them.
const MAIN: NodeId = NodeId("main");
/// The tab strip.
pub const TABS: NodeId = NodeId("tabs");
/// The panes and what is beside them.
const BESIDE: NodeId = NodeId("beside");
/// The panes.
pub const PANES: NodeId = NodeId("panes");
/// The chat.
pub const CHAT: NodeId = NodeId("chat");
/// The helper shells.
pub const SHELLS: NodeId = NodeId("shells");
/// The extension.
pub const EXTENSION: NodeId = NodeId("extension");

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
        ..node(MAIN, Holds::Column(vec![tabs(look), beside(look)]), Length::Rest(1.0))
    };
    node(WINDOW, Holds::Row(vec![sidebar(look), main]), Length::Rest(1.0))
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
    Node {
        least: SIDEBAR_MIN,
        most: SIDEBAR_MAX,
        without_room: WithoutRoom::Fold(rail),
        claim: 0,
        inset: Sides { left: inset, top: inset, right: SHORT_OF_EDGE, bottom: inset },
        ..node(SIDEBAR, Holds::Column(vec![machines(), agents(), account()]), Length::Fixed(SIDEBAR_DEFAULT))
    }
}

fn machines() -> Node {
    node(MACHINES, Holds::Block(Block::Machines), Length::Rest(1.0))
}

fn agents() -> Node {
    let size = Length::Content { share: AGENTS_SHARE };
    Node { gap: SECTION_GAP, ..node(AGENTS, Holds::Block(Block::Agents), size) }
}

fn account() -> Node {
    fixed(ACCOUNT, Block::Account, FOOTER)
}

fn tabs(look: &LookNumbers) -> Node {
    fixed(TABS, Block::Tabs, look.strip)
}

/// The panes, and what opens beside them.
fn beside(look: &LookNumbers) -> Node {
    let gap = look.gap;
    let panes = Node { least: PANES_LEAST, ..node(PANES, Holds::Block(Block::Panes), Length::Rest(1.0)) };
    let extension = Node {
        without_room: WithoutRoom::Cover { under: EXTENSION_WIDTH + PANES_BESIDE_EXTENSION },
        claim: 0,
        gap,
        ..fixed(EXTENSION, Block::Extension, EXTENSION_WIDTH - gap)
    };
    let chat = Node { claim: 1, gap, ..fixed(CHAT, Block::Chat, SIDE_PANEL) };
    let shells = Node { claim: 2, gap, ..fixed(SHELLS, Block::Shells, SIDE_PANEL) };
    let closes = |node: Node| Node { without_room: WithoutRoom::Close, ..node };
    let nodes = vec![panes, closes(chat), closes(shells), extension];
    Node { gap: look.inset, ..node(BESIDE, Holds::Row(nodes), Length::Rest(1.0)) }
}

/// A block of one length, whatever its siblings are.
fn fixed(id: NodeId, block: Block, len: f32) -> Node {
    Node { least: len, ..node(id, Holds::Block(block), Length::Fixed(len)) }
}

fn node(id: NodeId, holds: Holds, size: Length) -> Node {
    Node {
        id,
        holds,
        size,
        least: 0.0,
        most: f32::INFINITY,
        without_room: WithoutRoom::Shrink,
        claim: 0,
        gap: 0.0,
        inset: Sides::default(),
    }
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
    if let WithoutRoom::Fold(rail) = &mut sidebar.without_room {
        rail.inset = flip(rail.inset);
    }
    let machines = Node { gap: SECTION_GAP, ..machines() };
    sidebar.holds = Holds::Column(vec![Node { gap: 0.0, ..agents() }, machines, account()]);
    node(WINDOW, Holds::Row(nodes), Length::Rest(1.0))
}
