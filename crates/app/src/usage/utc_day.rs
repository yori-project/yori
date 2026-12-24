//! A UTC day, as reports are counted by.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const SECONDS: u64 = 86_400;

/// A UTC day, in days since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct UtcDay(pub u64);

impl UtcDay {
    /// The day it is now.
    pub fn today() -> UtcDay {
        UtcDay::of(SystemTime::now())
    }

    /// The day `at` is in; a clock set before 1970 counts as its first day.
    fn of(at: SystemTime) -> UtcDay {
        UtcDay(at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() / SECONDS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_day_turns_at_utc_midnight() {
        // 2026-12-23T23:59:59Z, and a second later.
        let last = UNIX_EPOCH + Duration::from_secs(1_798_070_399);
        assert_eq!(UtcDay::of(last), UtcDay(20_810));
        assert_eq!(UtcDay::of(last + Duration::from_secs(1)), UtcDay(20_811));
        assert_eq!(UtcDay::of(UNIX_EPOCH - Duration::from_secs(1)), UtcDay(0));
    }
}
