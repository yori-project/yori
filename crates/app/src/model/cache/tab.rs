//! A tab's tree as written down: the launch cache's, and `window-state.json`'s
//! own tabs. Every struct keeps the keys a later release added
//! ([`OtherKeys`]), so a rewrite of `window-state.json` writes them back; a node
//! of a kind this release doesn't know, or an axis it doesn't, doesn't
//! read as a tab at all, so `window-state.json` keeps that tab whole.

use serde::{Deserialize, Serialize};
use yori_client::{Axis, Node, PaneId, Ratio, SplitId, TerminalId};
use yori_proto::keeping::OtherKeys;

/// A tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CTab {
    /// Its id (`#` and 16 hex digits).
    pub id: String,
    /// Its panes.
    pub root: CNode,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// A pane or a split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CNode {
    /// A pane.
    Pane {
        /// Its id.
        id: String,
        /// Its terminal's id.
        terminal: String,
        /// The keys a later release added, written back as they were.
        #[serde(flatten)]
        other: OtherKeys,
    },
    /// A split.
    Split {
        /// Its id.
        id: String,
        /// Which way it divides.
        axis: CAxis,
        /// The first part's share.
        ratio: f32,
        /// Left or top.
        first: Box<CNode>,
        /// Right or bottom.
        second: Box<CNode>,
        /// The keys a later release added, written back as they were.
        #[serde(flatten)]
        other: OtherKeys,
    },
}

/// Which way a split divides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CAxis {
    /// Side by side.
    Right,
    /// One above the other.
    Down,
}

impl CNode {
    /// Its id, whichever it is.
    pub fn id(&self) -> &str {
        match self {
            CNode::Pane { id, .. } | CNode::Split { id, .. } => id,
        }
    }

    /// The keys a later release added to it.
    pub fn other(&self) -> &OtherKeys {
        match self {
            CNode::Pane { other, .. } | CNode::Split { other, .. } => other,
        }
    }
}

/// `tab` as written down.
pub fn tab_out(tab: &yori_client::Tab) -> CTab {
    CTab { id: tab.id.to_string(), root: node_out(&tab.root), other: OtherKeys::default() }
}

/// `tab` as read back; `None` for one that isn't one (an id or a ratio
/// that isn't).
pub fn tab_in(tab: &CTab) -> Option<yori_client::Tab> {
    Some(yori_client::Tab { id: yori_client::TabId::parse(&tab.id)?, root: node_in(&tab.root)? })
}

/// A tree as written down.
pub fn node_out(node: &Node) -> CNode {
    match node {
        Node::Pane { id, terminal } => {
            CNode::Pane { id: id.to_string(), terminal: terminal.as_str().to_string(), other: OtherKeys::default() }
        }
        Node::Split { id, axis, ratio, first, second } => CNode::Split {
            id: id.to_string(),
            axis: match axis {
                Axis::Right => CAxis::Right,
                Axis::Down => CAxis::Down,
            },
            ratio: ratio.share(),
            first: Box::new(node_out(first)),
            second: Box::new(node_out(second)),
            other: OtherKeys::default(),
        },
    }
}

/// A tree as read back; `None` for one that isn't one (an id or a ratio that isn't).
pub fn node_in(node: &CNode) -> Option<Node> {
    Some(match node {
        CNode::Pane { id, terminal, .. } => {
            Node::Pane { id: PaneId::parse(id)?, terminal: TerminalId::new(terminal.clone()) }
        }
        CNode::Split { id, axis, ratio, first, second, .. } => Node::Split {
            id: SplitId::parse(id)?,
            axis: match axis {
                CAxis::Right => Axis::Right,
                CAxis::Down => Axis::Down,
            },
            ratio: Ratio::new(*ratio)?,
            first: Box::new(node_in(first)?),
            second: Box::new(node_in(second)?),
        },
    })
}
