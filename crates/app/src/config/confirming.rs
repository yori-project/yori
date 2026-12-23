//! When usage reports left out of `settings.toml` count as on. A file being
//! saved, synced or checked out is missing or cut short for a moment, and
//! then says nothing of someone who turned them off: only a second read
//! that still finds nothing makes them on. The decision alone, by the clock
//! it is given.

use crate::model::settings::UsageReports;
use std::time::{Duration, Instant};

/// How long after the first read that finds nothing the second is made:
/// longer than an editor, a sync tool or a git checkout takes to put the
/// file back.
pub(super) const CONFIRM_AFTER: Duration = Duration::from_secs(10);

/// What the reads of `settings.toml` have said of usage reports.
#[derive(Debug)]
pub(super) struct Confirming {
    after: Duration,
    reads: Reads,
}

#[derive(Debug, Clone, Copy)]
enum Reads {
    /// The last said something, or there was none.
    Said,
    /// Each since then has found nothing.
    LeftOutSince(Instant),
    /// They have for long enough.
    Confirmed,
}

impl Confirming {
    /// With nothing read yet, the second read `after` the first.
    pub fn new(after: Duration) -> Confirming {
        Confirming { after, reads: Reads::Said }
    }

    /// The file, read `now`, gives `read`: what applies.
    pub fn applies(&mut self, read: UsageReports, now: Instant) -> UsageReports {
        self.reads = match (read, self.reads) {
            (UsageReports::On | UsageReports::Off | UsageReports::Unknown, _) => Reads::Said,
            (UsageReports::LeftOut, Reads::Said) => Reads::LeftOutSince(now),
            (UsageReports::LeftOut, Reads::LeftOutSince(since)) if now < since + self.after => self.reads,
            (UsageReports::LeftOut, Reads::LeftOutSince(_) | Reads::Confirmed) => Reads::Confirmed,
        };
        if matches!(self.reads, Reads::Confirmed) { UsageReports::On } else { read }
    }

    /// When the file is to be read again, if it is.
    pub fn read_again_at(&self) -> Option<Instant> {
        match self.reads {
            Reads::LeftOutSince(since) => Some(since + self.after),
            Reads::Said | Reads::Confirmed => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use UsageReports::{LeftOut, Off, On, Unknown};

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn left_out_is_on_only_once_a_later_read_agrees() {
        let start = Instant::now();
        let mut reads = Confirming::new(CONFIRM_AFTER);
        assert_eq!(reads.applies(LeftOut, start), LeftOut);
        // A read sooner (the window focused) neither confirms nor puts it off.
        assert_eq!(reads.applies(LeftOut, start + CONFIRM_AFTER - SECOND), LeftOut);
        assert_eq!(reads.read_again_at(), Some(start + CONFIRM_AFTER));
        assert_eq!(reads.applies(LeftOut, start + CONFIRM_AFTER), On);
        assert_eq!(reads.read_again_at(), None);
        assert_eq!(reads.applies(LeftOut, start + CONFIRM_AFTER + SECOND), On, "and stays on");
    }

    #[test]
    fn a_file_back_in_time_was_never_on() {
        let start = Instant::now();
        for back in [Off, Unknown] {
            let mut reads = Confirming::new(CONFIRM_AFTER);
            assert_eq!(reads.applies(back, start), back);
            assert_eq!(reads.applies(LeftOut, start + SECOND), LeftOut);
            assert_eq!(reads.applies(back, start + 2 * SECOND), back);
            assert_eq!(reads.read_again_at(), None);
            // Missing again: the wait starts over.
            let again = start + 2 * CONFIRM_AFTER;
            assert_eq!(reads.applies(LeftOut, again), LeftOut);
            assert_eq!(reads.read_again_at(), Some(again + CONFIRM_AFTER));
        }
    }

    #[test]
    fn what_the_file_says_applies_at_once() {
        let mut reads = Confirming::new(CONFIRM_AFTER);
        for said in [On, Off, Unknown, On] {
            assert_eq!(reads.applies(said, Instant::now()), said);
            assert_eq!(reads.read_again_at(), None);
        }
    }
}
