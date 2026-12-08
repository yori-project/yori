//! One pane or split of a tab as the app draws it, and the edits made to that tree.

use yori_client::{Axis, Node, PaneId, Ratio, SplitId, TerminalId};

/// One pane or split of a tab, as the app draws it: a pane may not have
/// its terminal yet (a split whose terminal is still being started).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SNode {
    /// A pane.
    Pane {
        /// Which pane.
        id: PaneId,
        /// What it shows, once started.
        terminal: Option<TerminalId>,
    },
    /// Two parts.
    Split {
        /// Which split.
        id: SplitId,
        /// Which way.
        axis: Axis,
        /// The first part's share.
        ratio: Ratio,
        /// Left or top.
        first: Box<SNode>,
        /// Right or bottom.
        second: Box<SNode>,
    },
}

/// A pane split in two: which pane, which way, the new split's id, and the
/// new pane with what it shows, once started.
pub(super) struct Splitting<'a> {
    pub(super) pane: PaneId,
    pub(super) axis: Axis,
    pub(super) split: SplitId,
    pub(super) new: PaneId,
    pub(super) terminal: &'a Option<TerminalId>,
}

impl SNode {
    /// A pane showing `terminal`.
    pub fn pane(id: PaneId, terminal: Option<TerminalId>) -> SNode {
        SNode::Pane { id, terminal }
    }

    /// Every pane, in tree order, with what it shows.
    pub fn panes(&self) -> Vec<(PaneId, Option<&TerminalId>)> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect<'a>(&'a self, out: &mut Vec<(PaneId, Option<&'a TerminalId>)>) {
        match self {
            SNode::Pane { id, terminal } => out.push((*id, terminal.as_ref())),
            SNode::Split { first, second, .. } => {
                first.collect(out);
                second.collect(out);
            }
        }
    }

    /// Whether `pane` is here.
    pub fn contains(&self, pane: PaneId) -> bool {
        self.panes().iter().any(|(p, _)| *p == pane)
    }

    /// Whether id `id` (a pane's or a split's) is used here.
    pub(super) fn uses(&self, id: u64) -> bool {
        match self {
            SNode::Pane { id: p, .. } => raw(*p) == id,
            SNode::Split { id: s, first, second, .. } => raw(*s) == id || first.uses(id) || second.uses(id),
        }
    }

    /// The split at `path` (from the root, `false` first, `true` second).
    pub fn split_at(&self, path: &[bool]) -> Option<SplitId> {
        match (self, path.split_first()) {
            (SNode::Split { id, .. }, None) => Some(*id),
            (SNode::Split { first, second, .. }, Some((side, rest))) => {
                if *side { second } else { first }.split_at(rest)
            }
            _ => None,
        }
    }

    /// Split pane `s.pane` (whether it is here): it first, the new pane second.
    pub(super) fn split_pane(&mut self, s: &Splitting) -> bool {
        match self {
            SNode::Pane { id, .. } if *id == s.pane => {
                let old = std::mem::replace(self, SNode::pane(s.pane, None));
                *self = SNode::Split {
                    id: s.split,
                    axis: s.axis,
                    ratio: Ratio::EVEN,
                    first: Box::new(old),
                    second: Box::new(SNode::pane(s.new, s.terminal.clone())),
                };
                true
            }
            SNode::Pane { .. } => false,
            SNode::Split { first, second, .. } => first.split_pane(s) || second.split_pane(s),
        }
    }

    /// Take `pane` out, its sibling taking the split's place; `None` when
    /// nothing is left.
    pub(super) fn without(self, pane: PaneId) -> Option<SNode> {
        match self {
            SNode::Pane { id, .. } if id == pane => None,
            SNode::Pane { .. } => Some(self),
            SNode::Split { id, axis, ratio, first, second } => match (first.without(pane), second.without(pane)) {
                (None, rest) | (rest, None) => rest,
                (Some(first), Some(second)) => {
                    Some(SNode::Split { id, axis, ratio, first: Box::new(first), second: Box::new(second) })
                }
            },
        }
    }

    /// What pane `pane` shows: `None` when it isn't here, `Some(None)`
    /// while its terminal is still starting.
    pub(super) fn terminal_of(&self, pane: PaneId) -> Option<Option<TerminalId>> {
        self.find(pane).map(|n| match n {
            SNode::Pane { terminal, .. } => terminal.clone(),
            SNode::Split { .. } => None,
        })
    }

    /// Pane `pane`'s node.
    pub(super) fn find(&self, pane: PaneId) -> Option<&SNode> {
        match self {
            SNode::Pane { id, .. } if *id == pane => Some(self),
            SNode::Pane { .. } => None,
            SNode::Split { first, second, .. } => first.find(pane).or_else(|| second.find(pane)),
        }
    }

    /// Pane `a` (showing `ta`) where `b` is, and `b` (showing `tb`) where
    /// `a` is.
    pub(super) fn swap(&mut self, a: PaneId, ta: &Option<TerminalId>, b: PaneId, tb: &Option<TerminalId>) {
        match self {
            SNode::Pane { id, terminal } if *id == a => (*id, *terminal) = (b, tb.clone()),
            SNode::Pane { id, terminal } if *id == b => (*id, *terminal) = (a, ta.clone()),
            SNode::Pane { .. } => {}
            SNode::Split { first, second, .. } => {
                first.swap(a, ta, b, tb);
                second.swap(a, ta, b, tb);
            }
        }
    }

    /// Put `with` where pane `pane` is: whether it was here.
    pub(super) fn replace_pane(&mut self, pane: PaneId, with: SNode) -> bool {
        match self {
            SNode::Pane { id, .. } if *id == pane => {
                *self = with;
                true
            }
            SNode::Pane { .. } => false,
            SNode::Split { first, second, .. } => {
                if first.contains(pane) {
                    first.replace_pane(pane, with)
                } else {
                    second.replace_pane(pane, with)
                }
            }
        }
    }

    pub(super) fn set_ratio(&mut self, split: SplitId, to: Ratio) -> bool {
        match self {
            SNode::Pane { .. } => false,
            SNode::Split { id, ratio, first, second, .. } => {
                if *id == split {
                    *ratio = to;
                    true
                } else {
                    first.set_ratio(split, to) || second.set_ratio(split, to)
                }
            }
        }
    }

    pub(super) fn set_terminal(&mut self, pane: PaneId, to: &TerminalId) -> bool {
        match self {
            SNode::Pane { id, terminal } if *id == pane => {
                *terminal = Some(to.clone());
                true
            }
            SNode::Pane { .. } => false,
            SNode::Split { first, second, .. } => first.set_terminal(pane, to) || second.set_terminal(pane, to),
        }
    }

    /// As the client crate's tree, once every pane has its terminal.
    pub fn to_node(&self) -> Option<Node> {
        Some(match self {
            SNode::Pane { id, terminal } => Node::Pane { id: *id, terminal: terminal.clone()? },
            SNode::Split { id, axis, ratio, first, second } => Node::Split {
                id: *id,
                axis: *axis,
                ratio: *ratio,
                first: Box::new(first.to_node()?),
                second: Box::new(second.to_node()?),
            },
        })
    }

    /// From the client crate's tree.
    pub fn from_node(node: &Node) -> SNode {
        match node {
            Node::Pane { id, terminal } => SNode::pane(*id, Some(terminal.clone())),
            Node::Split { id, axis, ratio, first, second } => SNode::Split {
                id: *id,
                axis: *axis,
                ratio: *ratio,
                first: Box::new(SNode::from_node(first)),
                second: Box::new(SNode::from_node(second)),
            },
        }
    }
}

/// An id's number, to tell ids of different kinds apart from each other
/// the way the daemon does (one id space per session).
pub(super) fn raw(id: impl std::fmt::Display) -> u64 {
    let text = id.to_string();
    u64::from_str_radix(text.trim_start_matches('#'), 16).unwrap_or(0)
}
