//! The app's side of each session's structure: the tabs and splits its machine's
//! daemon keeps, with this app's own edits drawn over them at once until
//! the daemon has answered each.
//!
//! An edit is an [`Op`] naming ids, never positions, made with fresh
//! ids so the app knows its own pane in the daemon's change. [`apply`](fn@apply) is the
//! app's own copy of what the daemon does with one, used only to draw it before
//! the daemon's answer: what is shown is always the daemon's last structure
//! with the edits it hasn't answered yet applied over it, in order. One the
//! daemon refuses is dropped, so it is undone in the next frame, and the pane
//! bar says why.

use yori_client::{Arrange, Axis, PaneId, Ratio, SplitId, Structure, Tab, TabId, TerminalId};

mod apply;
mod snode;

pub use apply::apply;
pub use snode::SNode;

/// One tab, as the app draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct STab {
    /// Which tab.
    pub id: TabId,
    /// Its panes.
    pub root: SNode,
}

/// The tabs of a structure, as the app draws them.
pub fn tabs_of(structure: &Structure) -> Vec<STab> {
    structure.tabs.iter().map(|t| STab { id: t.id, root: SNode::from_node(&t.root) }).collect()
}

/// One edit to a session's structure, as the app makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// Give a session with no tabs these.
    Begin(Vec<STab>),
    /// A new tab of one pane, before `before` (`None`: at the end).
    AddTab {
        /// The new tab.
        tab: TabId,
        /// Its pane.
        pane: PaneId,
        /// What it shows, once started.
        terminal: Option<TerminalId>,
        /// Where it goes.
        before: Option<TabId>,
    },
    /// Close a tab with its panes.
    CloseTab(TabId),
    /// Move a tab before `before` (`None`: to the end).
    MoveTab {
        /// The tab.
        tab: TabId,
        /// Where it goes.
        before: Option<TabId>,
    },
    /// Split `pane`: a new pane `new` beside it.
    Split {
        /// The pane split.
        pane: PaneId,
        /// Which way.
        axis: Axis,
        /// The new split.
        split: SplitId,
        /// The new pane.
        new: PaneId,
        /// What it shows, once started.
        terminal: Option<TerminalId>,
    },
    /// Close a pane.
    ClosePane(PaneId),
    /// Set a split's ratio.
    SetRatio {
        /// The split.
        split: SplitId,
        /// Its first part's share.
        ratio: Ratio,
    },
    /// A pane out of its split into a new tab `tab` of its own, before
    /// `before` (`None`: at the end), keeping its id and its terminal. A
    /// solo session's only: this device's own, never sent.
    ToTab {
        /// The pane.
        pane: PaneId,
        /// Its new tab.
        tab: TabId,
        /// Where it goes.
        before: Option<TabId>,
    },
    /// A pane dropped onto another pane of its tab: beside it, splitting it
    /// with a new split `split`, or in its place, the two swapped. A solo
    /// session's only, never sent.
    MovePane {
        /// The pane moved.
        pane: PaneId,
        /// The pane it is dropped on.
        onto: PaneId,
        /// Where.
        side: Side,
        /// The new split, for a side.
        split: SplitId,
    },
}

/// Where a pane dropped onto another goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// Left of it.
    Left,
    /// Right of it.
    Right,
    /// Above it.
    Up,
    /// Below it.
    Down,
    /// In its place, and it in the moved pane's.
    Swap,
}

impl Side {
    /// Its name, as `state` and the automation socket say it.
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
            Side::Up => "up",
            Side::Down => "down",
            Side::Swap => "swap",
        }
    }

    /// The side named `name`.
    pub fn parse(name: &str) -> Option<Side> {
        [Side::Left, Side::Right, Side::Up, Side::Down, Side::Swap].into_iter().find(|s| s.as_str() == name)
    }
}

impl Op {
    /// Whether it closes a tab or a pane.
    pub fn closes(&self) -> bool {
        matches!(self, Op::CloseTab(_) | Op::ClosePane(_))
    }

    /// Whether it is this device's own alone, never sent to a machine: a
    /// solo session's.
    pub fn local(&self) -> bool {
        matches!(self, Op::ToTab { .. } | Op::MovePane { .. })
    }

    /// Whether it can be kept or sent now: every terminal it names has
    /// started.
    pub fn ready(&self) -> bool {
        self.local() || self.to_arrange().is_some()
    }

    /// The pane whose terminal is still being started, if this edit waits
    /// for one.
    pub fn waits_for(&self) -> Option<PaneId> {
        match self {
            Op::AddTab { pane, terminal: None, .. } | Op::Split { new: pane, terminal: None, .. } => Some(*pane),
            Op::Begin(tabs) => tabs.iter().flat_map(|t| t.root.panes()).find(|(_, t)| t.is_none()).map(|(p, _)| p),
            _ => None,
        }
    }

    /// The terminal for `pane`, once it has started.
    pub fn started(&mut self, pane: PaneId, terminal: &TerminalId) -> bool {
        match self {
            Op::AddTab { pane: p, terminal: t, .. } | Op::Split { new: p, terminal: t, .. } if *p == pane => {
                *t = Some(terminal.clone());
                true
            }
            Op::Begin(tabs) => tabs.iter_mut().any(|t| t.root.set_terminal(pane, terminal)),
            _ => false,
        }
    }

    /// The new tabs it makes.
    pub fn new_tabs(&self) -> Vec<TabId> {
        match self {
            Op::Begin(tabs) => tabs.iter().map(|t| t.id).collect(),
            Op::AddTab { tab, .. } | Op::ToTab { tab, .. } => vec![*tab],
            _ => Vec::new(),
        }
    }

    /// The new panes it makes.
    pub fn new_panes(&self) -> Vec<PaneId> {
        match self {
            Op::Begin(tabs) => tabs.iter().flat_map(|t| t.root.panes()).map(|(p, _)| p).collect(),
            Op::AddTab { pane, .. } | Op::Split { new: pane, .. } => vec![*pane],
            _ => Vec::new(),
        }
    }

    /// The edit the daemon is sent, once every terminal it names is known.
    pub fn to_arrange(&self) -> Option<Arrange> {
        match self {
            Op::Begin(tabs) => arrange_begin(tabs),
            Op::AddTab { tab, pane, terminal, before } => {
                terminal.clone().map(|terminal| Arrange::AddTab { tab: *tab, pane: *pane, terminal, before: *before })
            }
            Op::CloseTab(tab) => Some(Arrange::CloseTab(*tab)),
            Op::MoveTab { tab, before } => Some(Arrange::MoveTab { tab: *tab, before: *before }),
            Op::Split { pane, axis, split, new, terminal } => terminal.clone().map(|terminal| Arrange::Split {
                pane: *pane,
                axis: *axis,
                split: *split,
                new: *new,
                terminal,
            }),
            Op::ClosePane(pane) => Some(Arrange::ClosePane(*pane)),
            Op::SetRatio { split, ratio } => Some(Arrange::SetRatio { split: *split, ratio: *ratio }),
            Op::ToTab { .. } | Op::MovePane { .. } => None,
        }
    }
}

/// [`Arrange::Begin`] with `tabs`, once every pane has its terminal.
fn arrange_begin(tabs: &[STab]) -> Option<Arrange> {
    let tabs = tabs.iter().map(|t| Some(Tab { id: t.id, root: t.root.to_node()? })).collect::<Option<Vec<_>>>()?;
    Some(Arrange::Begin(tabs))
}

#[cfg(test)]
mod tests;
