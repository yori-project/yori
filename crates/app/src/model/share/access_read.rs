//! Who has access to one machine, as read for every Share dialog and
//! person card that wants it: one read at a time, each numbered, at most
//! one a [`READ_EVERY`].

use super::{Access, READ_EVERY};
use std::time::Instant;

/// Who has access to a machine, and its reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AccessRead {
    /// Who has access, as last read; `None` until read.
    pub access: Option<Access>,
    /// The read awaited, by its number: only its answer is taken, so an
    /// older answer never lands after a newer one.
    pub reading: Option<u64>,
    /// When it was last asked.
    pub read_at: Option<Instant>,
    /// Another read is wanted once [`READ_EVERY`] has passed.
    pub read_again: bool,
}

impl AccessRead {
    /// Whether a read may go now: none awaited, and none in the last
    /// [`READ_EVERY`].
    pub fn read_due(&self, now: Instant) -> bool {
        self.reading.is_none() && self.read_at.is_none_or(|at| now >= at + READ_EVERY)
    }

    /// When a read held back is due, if one is.
    pub fn due_at(&self) -> Option<Instant> {
        if !self.read_again || self.reading.is_some() {
            return None;
        }
        Some(self.read_at.map_or_else(Instant::now, |at| at + READ_EVERY))
    }
}
