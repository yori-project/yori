//! Where the window's blocks go: a tree of them ([`Node`]), what places it
//! ([`arrange`]), and Yori's own ([`yori`]). Pure: a tree, a window's size
//! and what its blocks ask for go in, and places come out. Nothing else
//! works out a block's place.
//!
//! Every length is a value in the tree, so what places it has no rule for
//! one kind of block.

mod arrange;
mod asks;
mod draws;
#[cfg(test)]
mod mirrored;
mod narrow;
mod node;
pub(crate) mod pieces;
mod places;
#[cfg(test)]
mod tests;
mod title;
mod yori;

pub use arrange::arrange;
pub use asks::{Ask, Asks, OwnParts};
pub use draws::{Draws, Side};
#[cfg(test)]
pub use mirrored::mirrored;
pub use narrow::Narrow;
pub use node::{Block, Holds, Node, NodeId, Stack, Switcher};
pub use node::{Extent, Float, Folded, Length, Near, Sides, WithoutRoom};
pub(crate) use pieces::Piece as LayoutPiece;
pub use places::{Place, Places, Spot};
pub use yori::{EXTENSION_WIDTH, LookNumbers, RAIL_CONTENT, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN};

pub(crate) type NodeSizes = std::collections::HashMap<NodeId, NodeMeasure>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NodeMeasure {
    pub font: Option<crate::model::look::fonts::Set>,
    pub numbers: LookNumbers,
    pub pane: super::theme::PaneMetrics,
    pub covers: bool,
}

/// Nodes of Yori's own tree, by name.
pub const SIDEBAR: &str = "sidebar";
/// See [`SIDEBAR`].
pub const MACHINES: &str = "machines";
/// See [`SIDEBAR`].
pub const AGENTS: &str = "agents";
/// See [`SIDEBAR`].
pub const ACCOUNT: &str = "account";
/// See [`SIDEBAR`].
pub const TABS: &str = "tabs";
/// See [`SIDEBAR`].
pub const PANES: &str = "panes";
/// See [`SIDEBAR`].
pub const CHAT: &str = "chat";
/// See [`SIDEBAR`].
pub const SHELLS: &str = "shells";
/// See [`SIDEBAR`].
pub const EXTENSION: &str = "extension";
