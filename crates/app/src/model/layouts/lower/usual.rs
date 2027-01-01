//! What each type of block is along its parent, left alone.

use crate::model::blocks::{Block, EXTENSION_WIDTH, Length, LookNumbers, Sides, WithoutRoom};
use crate::model::sidebar::FOOTER;

/// The least width, or height, of what terminals are in.
const PANES_LEAST: f32 = 200.0;
/// The least width of a list.
const LIST_LEAST: f32 = 160.0;
/// The share of a column's height a list of agents keeps.
const AGENTS_SHARE: f32 = 0.4;

/// The way a row or a column goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Axis {
    Across,
    Down,
}

impl Axis {
    pub(super) fn other(self) -> Axis {
        if self == Axis::Across { Axis::Down } else { Axis::Across }
    }

    /// The two of `sides` that are along it.
    pub(super) fn ends(self, sides: &Sides) -> (f32, f32) {
        match self {
            Axis::Across => (sides.left, sides.right),
            Axis::Down => (sides.top, sides.bottom),
        }
    }

    pub(super) fn start(self, sides: &mut Sides) -> &mut f32 {
        if self == Axis::Across { &mut sides.left } else { &mut sides.top }
    }

    pub(super) fn end(self, sides: &mut Sides) -> &mut f32 {
        if self == Axis::Across { &mut sides.right } else { &mut sides.bottom }
    }
}

/// How a node is where its file doesn't say.
pub(super) struct Usual {
    pub(super) size: Length,
    pub(super) least: f32,
    pub(super) without_room: WithoutRoom,
}

/// `block` in a row or a column, `gap` after its sibling.
pub(super) fn usual(block: Block, axis: Axis, gap: f32, look: &LookNumbers) -> Usual {
    use WithoutRoom::{Close, Fold, Shrink};
    let of = |size, least, without_room| Usual { size, least, without_room };
    let fixed = |len, without_room| of(Length::Fixed(len), len, without_room);
    let rest = |least, without_room| of(Length::Rest(1.0), least, without_room);
    match (block, axis) {
        (Block::Panes | Block::Terminal, _) | (Block::Tabs, Axis::Across) => rest(PANES_LEAST, Shrink),
        (Block::Tabs, Axis::Down) => fixed(look.strip, Shrink),
        (Block::Machines | Block::Files | Block::Account, Axis::Across) => of(Length::Fixed(260.0), LIST_LEAST, Fold),
        (Block::Machines | Block::Files, Axis::Down) | (Block::Empty, _) => rest(0.0, Shrink),
        (Block::Agents, Axis::Across) => of(Length::Fixed(300.0), LIST_LEAST, Fold),
        (Block::Agents, Axis::Down) => of(Length::Content { share: AGENTS_SHARE }, 0.0, Shrink),
        (Block::Account, Axis::Down) => fixed(FOOTER, Shrink),
        (Block::Chat | Block::Shells, Axis::Across) => of(Length::Fixed(360.0), 280.0, Close),
        (Block::Extension, Axis::Across) => fixed(EXTENSION_WIDTH - gap, Close),
        (Block::Chat | Block::Shells | Block::Extension, Axis::Down) => rest(200.0, Close),
    }
}
