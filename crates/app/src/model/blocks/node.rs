//! A tree of blocks: rows, columns and stacks of them, and what floats over
//! any of them.

use super::narrow::Narrow;
use crate::model::layout::Rect;
use std::fmt;
use std::sync::Arc;

/// A node's name, unique in its tree.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(Arc<str>);

/// A block of the window, or a row, a column or a stack of them.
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
    /// How it is while folded, by itself or by the person.
    pub folded: Folded,
    /// When it takes its room among its siblings: the lowest first.
    pub claim: u16,
    /// Kept between it and the sibling before it, whose slot has it.
    pub gap: f32,
    /// From its slot in to its content, over its share of its parent's.
    pub inset: Sides,
    /// Over its content, each over those before it.
    pub floats: Vec<Float>,
    /// What it draws of its own.
    pub draws: Draws,
    /// It isn't shown until the person shows it.
    pub hidden: bool,
    /// It is folded until the person unfolds it.
    pub starts_folded: bool,
    /// What it is instead in a window narrower than each says.
    pub narrow: Vec<Narrow>,
}

/// What a node is.
#[derive(Debug, Clone, PartialEq)]
pub enum Holds {
    /// Nodes side by side.
    Row(Vec<Node>),
    /// Nodes one over the other.
    Column(Vec<Node>),
    /// Nodes of which one is shown at a time.
    Stack(Stack),
    /// Something drawn.
    Block(Block),
}

/// Nodes of which one is shown at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct Stack {
    /// Them all.
    pub nodes: Vec<Node>,
    /// The one shown at first: else the first of them.
    pub first: Option<NodeId>,
    /// The row that turns it.
    pub switcher: Switcher,
}

/// The row of names that turns a stack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Switcher {
    /// There is none.
    None,
    /// Over what is shown, this high.
    Top(f32),
    /// Under it, this high.
    Bottom(f32),
}

/// Each thing a window draws in a block of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Block {
    /// The machines, their folders, pins and sessions.
    Machines,
    /// Each machine's folders and pins alone.
    Files,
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
    /// Nothing but its room.
    Empty,
}

/// What a node draws of its own, or says about how it is drawn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Draws {
    /// The sidebar's card is behind it.
    pub card: bool,
    /// Over a column's first node, in order.
    pub head: Vec<HeadPiece>,
    /// How far down the column its head starts.
    pub head_level: f32,
    /// The side of it that can be dragged to size it.
    pub edge: Option<Side>,
    /// A list of machines leaves out their folders and pins.
    pub without_folders: bool,
    /// A list of agents has every one, not the window's alone.
    pub every_agent: bool,
}

/// A part of a column's head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadPiece {
    /// The logo and the name.
    Logo,
    /// The button that folds the column.
    Collapse,
}

/// A side of a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

/// A node over another.
#[derive(Debug, Clone, PartialEq)]
pub struct Float {
    /// The node. Its size, least, most, gap and claim say nothing.
    pub node: Node,
    /// Which sides it is near, across and down.
    pub at: (Near, Near),
    /// How far in from them.
    pub from: (f32, f32),
    /// How wide it is.
    pub width: Extent,
    /// How high it is.
    pub height: Extent,
}

/// Where something is along a longer thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Near {
    Start,
    Middle,
    End,
}

/// How far a float reaches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Extent {
    /// This many logical pixels.
    Fixed(f32),
    /// This share of what it is over, from 0 to 1.
    Share(f32),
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
    /// It is folded ([`Node::folded`]): one slot, with nothing of its own
    /// nodes placed.
    Fold,
    /// It isn't placed ([`super::Places::closed`] names it).
    Close,
    /// It goes over its neighbour, which keeps its room, where its parent
    /// has less than `under` to give.
    Cover {
        /// In logical pixels.
        under: f32,
    },
}

/// A node while it is folded.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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

impl NodeId {
    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for NodeId {
    fn from(name: &str) -> NodeId {
        NodeId(name.into())
    }
}

impl AsRef<str> for NodeId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl Holds {
    /// The name of a row, as [`Node::kind`] gives it.
    pub const ROW: &str = "row";
    /// Of a column.
    pub const COLUMN: &str = "column";
    /// Of a stack.
    pub const STACK: &str = "stack";
}

impl Block {
    /// Its name in a layout's file and automation's `state`.
    pub fn as_str(self) -> &'static str {
        match self {
            Block::Machines => "machines",
            Block::Files => "files",
            Block::Agents => "agents",
            Block::Account => "account",
            Block::Tabs => "tabs",
            Block::Panes => "panes",
            Block::Chat => "chat",
            Block::Shells => "shells",
            Block::Extension => "extension",
            Block::Empty => "empty",
        }
    }

    /// Whether it is one of the lists, which scroll and are drawn on a card.
    pub fn is_list(self) -> bool {
        matches!(self, Block::Machines | Block::Files | Block::Agents)
    }
}

impl Node {
    /// A node that shares what its siblings leave, with nothing else said of it.
    pub fn new(id: &str, holds: Holds) -> Node {
        Node {
            id: id.into(),
            holds,
            size: Length::Rest(1.0),
            least: 0.0,
            most: f32::INFINITY,
            without_room: WithoutRoom::Shrink,
            folded: Folded::default(),
            claim: 0,
            gap: 0.0,
            inset: Sides::default(),
            floats: Vec::new(),
            draws: Draws::default(),
            hidden: false,
            starts_folded: false,
            narrow: Vec::new(),
        }
    }

    /// The nodes in it, but for those that float over it.
    pub fn nodes(&self) -> &[Node] {
        match &self.holds {
            Holds::Row(nodes) | Holds::Column(nodes) => nodes,
            Holds::Stack(stack) => &stack.nodes,
            Holds::Block(_) => &[],
        }
    }

    /// What it draws, unless it holds other nodes.
    pub fn block(&self) -> Option<Block> {
        if let Holds::Block(block) = self.holds { Some(block) } else { None }
    }

    /// Its kind's name in a layout's file and automation's `state`.
    pub fn kind(&self) -> &'static str {
        match &self.holds {
            Holds::Row(_) => Holds::ROW,
            Holds::Column(_) => Holds::COLUMN,
            Holds::Stack(_) => Holds::STACK,
            Holds::Block(block) => block.as_str(),
        }
    }

    /// It, and all that is in it or over it.
    pub fn walk(&self) -> impl Iterator<Item = &Node> {
        let mut waiting = vec![self];
        std::iter::from_fn(move || {
            let node = waiting.pop()?;
            waiting.extend(node.floats.iter().rev().map(|float| &float.node));
            waiting.extend(node.nodes().iter().rev());
            Some(node)
        })
    }

    /// The node of it that `sidebar.toggle` folds: the first with the button
    /// that does, else the first that folds.
    pub fn sidebar(&self) -> Option<&Node> {
        let has_button = |node: &&Node| node.draws.head.contains(&HeadPiece::Collapse);
        let shown = || self.walk().filter(|node| !node.hidden);
        shown().find(has_button).or_else(|| shown().find(|node| node.without_room == WithoutRoom::Fold))
    }

    /// The nodes from it down to the first that is `wanted`, that one last;
    /// none if there is no such node.
    pub fn path_to(&self, wanted: &dyn Fn(&Node) -> bool) -> Vec<&Node> {
        if wanted(self) {
            return vec![self];
        }
        let inner = self.nodes().iter().chain(self.floats.iter().map(|float| &float.node));
        for node in inner {
            let mut path = node.path_to(wanted);
            if !path.is_empty() {
                path.insert(0, self);
                return path;
            }
        }
        Vec::new()
    }

    /// Whether `block` is anywhere in it.
    pub fn has(&self, block: Block) -> bool {
        self.walk().any(|node| node.block() == Some(block))
    }
}

impl Switcher {
    /// Its own part of `whole`, and what it leaves.
    pub(super) fn split(self, whole: Rect) -> (Option<Rect>, Rect) {
        let (Switcher::Top(h) | Switcher::Bottom(h)) = self else { return (None, whole) };
        let h = h.min(whole.h);
        let left = Rect { h: whole.h - h, ..whole };
        match self {
            Switcher::Bottom(_) => (Some(Rect { y: whole.bottom() - h, h, ..whole }), left),
            Switcher::None | Switcher::Top(_) => (Some(Rect { h, ..whole }), Rect { y: whole.y + h, ..left }),
        }
    }
}

impl Extent {
    /// How far it reaches over something `whole` long, never past it.
    pub(super) fn of(self, whole: f32) -> f32 {
        match self {
            Extent::Fixed(len) => len.min(whole),
            Extent::Share(share) => share * whole,
        }
    }
}
