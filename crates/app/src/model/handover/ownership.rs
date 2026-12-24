use super::Context;
use crate::model::layout::WindowId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReviewId {
    window: WindowId,
    created: u64,
}

impl ReviewId {
    pub(super) fn new(window: WindowId, created: u64) -> Self {
        Self { window, created }
    }

    pub(crate) fn window(self) -> WindowId {
        self.window
    }

    pub(crate) fn id(self) -> u64 {
        self.created
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardTarget {
    pub(crate) review: ReviewId,
    pub(crate) generation: u64,
}

pub(crate) enum Operation {
    Include(Context),
    Start,
    Paste,
}
