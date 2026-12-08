//! A tab or a group being dragged in the tab strip, and where it would
//! land. Its own module as the drag's state the strip is drawn with.

use crate::model::layout::{PaneId, TabId};

/// What the strip draws as being dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StripDrag {
    /// A tab, lifted: it follows the pointer's `x` along the strip, held
    /// `grab` px from its left edge, the other tabs making way.
    Tab {
        /// The tab.
        tab: TabId,
        /// The pointer's x.
        x: f32,
        /// Where on the tab it was taken.
        grab: f32,
        /// Out of the strip: the pointer, which it follows
        /// anywhere in the window; the strip closes up where it was.
        out: Option<(f32, f32)>,
        /// Another window's tab over this window's strip: only
        /// the gap where it would land is drawn here.
        foreign: bool,
    },
    /// The group of this tab, by its label.
    Group(TabId),
    /// A pane lifted by its bar: a tab of its icon and title follows the
    /// pointer; over a strip its session's group makes way, over another
    /// pane of its tab the part it would take shows.
    Pane {
        /// The pane.
        pane: PaneId,
        /// The pointer.
        at: (f32, f32),
        /// The pane it would be dropped on, and where.
        onto: Option<(PaneId, crate::model::structure::Side)>,
        /// A shared session's, lifted by its Owner: over a strip, a
        /// new group makes way for it between the groups there.
        private: bool,
    },
}

impl StripDrag {
    /// The tab this lifts, if it lifts one.
    pub(super) fn tab(&self) -> Option<TabId> {
        match self {
            StripDrag::Tab { tab, out: None, foreign: false, .. } => Some(*tab),
            _ => None,
        }
    }
}

/// Where a tab or pane let go over the strip lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripDrop {
    /// Before this tab of its session's group, or at its end.
    At(Option<TabId>),
    /// Over another session's group: a tab goes back where it was.
    Away,
    /// A group of its own, for a terminal taken to a private session: before
    /// the group of this tab (its first), or after every session's group.
    Group(Option<TabId>),
}
