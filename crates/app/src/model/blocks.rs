//! Where the window's blocks go: a tree of them ([`Node`]), what places it
//! ([`arrange`]), and Yori's own ([`yori`]). Pure: a tree, a window's size
//! and what its blocks ask for go in, and places come out. Nothing else
//! works out a block's place.
//!
//! Every length is a value in the tree, so what places it has no rule for
//! one kind of block.

mod arrange;
mod places;
#[cfg(test)]
mod tests;
mod yori;

pub use arrange::{arrange, arrange_inside};
pub use places::{Place, Places, Spot};
#[cfg(test)]
pub use yori::mirrored;
pub use yori::{AGENTS, CHAT, EXTENSION, LookNumbers, MACHINES, PANES, SHELLS, SIDEBAR, TABS, yori};
pub use yori::{EXTENSION_WIDTH, RAIL_CONTENT, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN};

/// A node's name, unique in its tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeId(pub &'static str);

/// A block of the window, or a row or a column of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Its name.
    pub id: NodeId,
    /// What it is.
    pub holds: Holds,
    /// How long it is along its parent.
    pub size: Length,
    /// The least it is, its insets included.
    pub least: f32,
    /// The most it is.
    pub most: f32,
    /// What it does where its siblings' least doesn't leave it its own.
    pub without_room: WithoutRoom,
    /// When it takes its room among its siblings: the lowest first.
    pub claim: u8,
    /// Kept between it and the sibling before it, whose slot has it.
    pub gap: f32,
    /// From its slot in to its content, over its share of its parent's.
    pub inset: Sides,
}

/// What a node is.
#[derive(Debug, Clone, PartialEq)]
pub enum Holds {
    /// Nodes side by side, at least one of them of [`Length::Rest`].
    Row(Vec<Node>),
    /// Nodes one over the other, at least one of them of [`Length::Rest`].
    Column(Vec<Node>),
    /// Something drawn.
    Block(Block),
}

/// Each thing a window draws in a block of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    /// The machines, their folders, pins and sessions.
    Machines,
    /// The agents, by what they are doing.
    Agents,
    /// This machine, "Add a machine" and the settings.
    Account,
    /// The tab strip.
    Tabs,
    /// The panes of the tab shown.
    Panes,
    /// A session's chat.
    Chat,
    /// A terminal's helper shells.
    Shells,
    /// The extension open beside the panes.
    Extension,
}

/// How long a node is along its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    /// This many logical pixels.
    Fixed(f32),
    /// What its siblings leave, shared by weight.
    Rest(f32),
    /// Its content's length, but where its siblings' content doesn't leave
    /// that much, the smaller of its content and `share` of what its parent
    /// has to give.
    Content {
        /// From 0 to 1.
        share: f32,
    },
}

/// What a node does without room for its least.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WithoutRoom {
    /// It is its least all the same.
    Shrink,
    /// It is folded: one slot, with nothing of its own nodes placed.
    Fold(Folded),
    /// It isn't placed ([`Places::closed`] names it).
    Close,
    /// It goes over its neighbour, which keeps its room, where its parent
    /// has less than `under` to give.
    Cover {
        /// In logical pixels.
        under: f32,
    },
}

/// A node while it is folded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Folded {
    /// How long it is.
    pub size: f32,
    /// From its slot in to its content.
    pub inset: Sides,
}

/// A distance from each side of a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sides {
    /// From the left.
    pub left: f32,
    /// From the top.
    pub top: f32,
    /// From the right.
    pub right: f32,
    /// From the bottom.
    pub bottom: f32,
}

/// What a node asks for in one window now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// It isn't shown.
    Closed,
    /// To be as long as its tree says.
    Usual,
    /// To be folded, whatever room there is.
    Folded,
    /// To be this long, between its least and its most.
    Chosen(f32),
    /// As [`Ask::Chosen`], and at its least where it has no room.
    Held(f32),
    /// All that its siblings' least leaves.
    Expanded,
    /// Its content is this long.
    Content(f32),
}

/// The room a column keeps for parts of its own, which no node of it has.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OwnParts {
    /// Over its first node, from its slot's top.
    pub top: f32,
    /// Over its last node, under the one before.
    pub over_last: f32,
}

/// What the nodes of a tree ask for in one window. One that asks for
/// nothing is as its tree says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Asks {
    of: Vec<(NodeId, Ask)>,
    own: Vec<(NodeId, OwnParts)>,
}

impl Asks {
    /// `node` asks for `ask`.
    pub fn with(mut self, node: NodeId, ask: Ask) -> Asks {
        self.of.push((node, ask));
        self
    }

    /// `column` keeps room for `parts` of its own.
    pub fn keeping(mut self, column: NodeId, parts: OwnParts) -> Asks {
        self.own.push((column, parts));
        self
    }

    fn of(&self, node: NodeId) -> Option<Ask> {
        self.of.iter().find(|(id, _)| *id == node).map(|(_, ask)| *ask)
    }

    fn own_parts(&self, column: NodeId) -> Option<OwnParts> {
        self.own.iter().find(|(id, _)| *id == column).map(|(_, parts)| *parts)
    }
}

impl Block {
    /// Its name in automation's `state`.
    pub fn as_str(self) -> &'static str {
        match self {
            Block::Machines => "machines",
            Block::Agents => "agents",
            Block::Account => "account",
            Block::Tabs => "tabs",
            Block::Panes => "panes",
            Block::Chat => "chat",
            Block::Shells => "shells",
            Block::Extension => "extension",
        }
    }
}

impl Node {
    /// The nodes in it.
    fn nodes(&self) -> &[Node] {
        match &self.holds {
            Holds::Row(nodes) | Holds::Column(nodes) => nodes,
            Holds::Block(_) => &[],
        }
    }

    /// Its kind's name in automation's `state`.
    fn kind(&self) -> &'static str {
        match &self.holds {
            Holds::Row(_) => "row",
            Holds::Column(_) => "column",
            Holds::Block(block) => block.as_str(),
        }
    }

    /// The node `id` in it, itself included.
    fn find(&self, id: NodeId) -> Option<&Node> {
        if self.id == id {
            return Some(self);
        }
        self.nodes().iter().find_map(|node| node.find(id))
    }
}
