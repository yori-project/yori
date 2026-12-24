//! Whether a report is due, and when a failed one is tried again: the
//! decisions alone, given the setting, what was last reported and the
//! clock. What was asked for before the setting changed or another report
//! began is known by its round, and comes to nothing.

use super::utc_day::UtcDay;
use crate::model::settings::UsageReports;
use std::time::{Duration, Instant};

/// How long after a day's first failure its report is tried again.
const FIRST_RETRY: Duration = Duration::from_secs(15 * 60);
/// How long after each later one.
const LATER_RETRY: Duration = Duration::from_secs(60 * 60);

/// The report under way, if there is one.
#[derive(Debug)]
pub(super) struct Reporter {
    consent: UsageReports,
    /// Counts the reports begun and the changes of the setting.
    round: u64,
    under_way: Option<UnderWay>,
}

#[derive(Debug, Clone, Copy)]
struct UnderWay {
    /// The day it is for.
    day: UtcDay,
    stage: Stage,
    /// Whether it has failed before.
    failed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    /// Its machines are being gathered.
    Gathering,
    /// It is on its way.
    Sending,
    /// It failed, and begins again then.
    Waiting(Instant),
}

impl Reporter {
    /// With nothing under way, and nothing allowed until the setting is told.
    pub fn new() -> Reporter {
        Reporter { consent: UsageReports::Unknown, round: 0, under_way: None }
    }

    /// The setting as it now is: whatever was under way is over.
    pub fn set_consent(&mut self, consent: UsageReports) {
        self.consent = consent;
        self.end();
    }

    /// The app was used `today`, and `reported` is the day last reported:
    /// the round to gather machines for, if a report is due.
    pub fn used(&mut self, today: UtcDay, reported: Option<UtcDay>) -> Option<u64> {
        let under_way = self.under_way.is_some_and(|report| report.day == today);
        if self.consent != UsageReports::On || reported == Some(today) || under_way {
            return None;
        }
        Some(self.begin(today, false))
    }

    /// The machines are gathered for `round`: whether its report is to be
    /// sent, `today` being the day it is now.
    pub fn gathered(&mut self, round: u64, today: UtcDay) -> bool {
        let Some(report) = self.at(round, Stage::Gathering) else { return false };
        if report.day != today {
            self.end();
            return false;
        }
        self.under_way = Some(UnderWay { stage: Stage::Sending, ..report });
        true
    }

    /// The collector took `round`'s report: the day that is now reported,
    /// unless the setting has changed since.
    pub fn accepted(&mut self, round: u64) -> Option<UtcDay> {
        let report = self.at(round, Stage::Sending)?;
        self.end();
        Some(report.day)
    }

    /// `round`'s report couldn't be sent, or wasn't taken.
    pub fn failed(&mut self, round: u64, now: Instant) {
        if let Some(report) = self.at(round, Stage::Sending) {
            let wait = if report.failed { LATER_RETRY } else { FIRST_RETRY };
            self.under_way = Some(UnderWay { stage: Stage::Waiting(now + wait), failed: true, ..report });
        }
    }

    /// When a failed report is tried again.
    pub fn retry_at(&self) -> Option<Instant> {
        match self.under_way?.stage {
            Stage::Waiting(until) => Some(until),
            Stage::Gathering | Stage::Sending => None,
        }
    }

    /// The round to gather machines for, if a failed report is due again.
    /// One whose day has ended is dropped.
    pub fn retry(&mut self, now: Instant, today: UtcDay) -> Option<u64> {
        let day = self.under_way.filter(|_| self.retry_at().is_some_and(|at| at <= now))?.day;
        if day != today {
            self.end();
            return None;
        }
        Some(self.begin(day, true))
    }

    fn begin(&mut self, day: UtcDay, failed: bool) -> u64 {
        self.round += 1;
        self.under_way = Some(UnderWay { day, stage: Stage::Gathering, failed });
        self.round
    }

    fn end(&mut self) {
        self.round += 1;
        self.under_way = None;
    }

    /// The report under way, while it is `round`'s and at `stage`.
    fn at(&self, round: u64, stage: Stage) -> Option<UnderWay> {
        self.under_way.filter(|report| self.round == round && report.stage == stage)
    }
}

#[cfg(test)]
mod tests;
