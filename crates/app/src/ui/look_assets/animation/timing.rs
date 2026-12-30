//! File time advances through dropped frames. Wall time starts at each
//! presentation, so a late decoder never incurs a backlog.
use std::time::{Duration, Instant};

pub(super) const INTERVAL: Duration = Duration::from_nanos(1_000_000_000u64.div_ceil(30));

#[derive(Default)]
pub(super) struct Cadence {
    skipped: Duration,
}

impl Cadence {
    pub fn after(&mut self, delay: Duration) -> Option<Duration> {
        // Zero-duration frames have no intrinsic rate. Show them at the cap.
        let delay = if delay.is_zero() { INTERVAL } else { delay };
        if delay <= self.skipped {
            self.skipped -= delay;
            return None;
        }
        let left = delay - self.skipped;
        self.skipped = INTERVAL.saturating_sub(left);
        Some(left.max(INTERVAL))
    }
}

#[derive(Default)]
pub(super) enum Clock {
    #[default]
    Idle,
    Running(Instant),
    Paused(Duration),
}

impl Clock {
    pub fn due(&self) -> Option<Instant> {
        match self {
            Self::Running(at) => Some(*at),
            _ => None,
        }
    }
    pub fn shown(&mut self, now: Instant, delay: Duration) {
        *self = Self::Running(now + delay);
    }
    pub fn pause(&mut self, now: Instant) {
        if let Self::Running(at) = self {
            *self = Self::Paused(at.saturating_duration_since(now));
        }
    }
    pub fn resume(&mut self, now: Instant) {
        if let Self::Paused(left) = *self {
            self.shown(now, left);
        }
    }
}
