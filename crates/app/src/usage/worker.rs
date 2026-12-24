//! The reporting thread: it keeps `usage.json`, waits, and has each report
//! sent on a thread of its own. What is due, and when, is the
//! [`Reporter`]'s to say.

use super::collector::Collector;
use super::consent::{Consent, SharedConsent};
use super::reporter::Reporter;
use super::saved::{Saved, UsageFile};
use super::sent_report::Report;
use super::utc_day::UtcDay;
use crate::model::settings::UsageReports;
use crate::model::workspace::app_version;
use crate::model::workspace::usage::Gathered;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Instant;
use yori_version::Version;

/// What the thread is told.
#[derive(Debug)]
pub(super) enum Heard {
    /// The setting changed, or is told for the first time.
    Consent(Consent),
    /// The app was used on this day.
    Used(UtcDay),
    /// The machines it asked for.
    Gathered(Gathered),
    /// How a send went.
    Sent {
        /// The report's round.
        round: u64,
        /// The install it was sent for.
        install: String,
        /// Whether the collector took it.
        accepted: bool,
    },
    /// The app is quitting.
    Stop,
}

/// The thread's own.
pub(super) struct Worker {
    collector: Option<Collector>,
    file: UsageFile,
    reporter: Reporter,
    /// The consent as it is now, whatever is still to be heard.
    shared: SharedConsent,
    /// The consent last heard of, which what is under way began with.
    given: Consent,
    /// Its own inbox, for the sends' answers.
    answers: mpsc::Sender<Heard>,
    /// Asks the window for the machines, for a round.
    gather: Box<dyn Fn(u64) + Send>,
}

impl Worker {
    pub fn new(
        collector: Option<Collector>,
        file: PathBuf,
        shared: SharedConsent,
        answers: mpsc::Sender<Heard>,
        gather: Box<dyn Fn(u64) + Send>,
    ) -> Worker {
        let given = shared.now();
        Worker { collector, file: UsageFile::at(file), reporter: Reporter::new(), shared, given, answers, gather }
    }

    /// Take in what is heard until the app quits, a failed report's retry
    /// in between. With none waiting it sleeps until it is told something.
    pub fn run(mut self, heard: &mpsc::Receiver<Heard>) {
        loop {
            let next = match self.reporter.retry_at() {
                Some(at) => heard.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(Heard::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(heard) => self.hear(heard),
                Err(RecvTimeoutError::Timeout) => {
                    let round = self.reporter.retry(Instant::now(), UtcDay::today());
                    self.ask_for_machines(round);
                }
            }
        }
    }

    fn hear(&mut self, heard: Heard) {
        match heard {
            Heard::Consent(consent) => {
                self.given = consent;
                self.reporter.set_consent(consent.setting);
                if consent.setting == UsageReports::Off {
                    self.file.delete();
                }
            }
            Heard::Used(today) => {
                let reported = self.file.read().and_then(|saved| saved.reported());
                let round = self.reporter.used(today, reported);
                self.ask_for_machines(round);
            }
            Heard::Gathered(gathered) => self.report(&gathered),
            Heard::Sent { round, install, accepted: true } => {
                if let Some(day) = self.reporter.accepted(round) {
                    // Where it can't be written, the next start sends it
                    // again, in place of this one.
                    let _ = self.file.note_reported(&install, day);
                }
            }
            Heard::Sent { round, accepted: false, .. } => self.reporter.failed(round, Instant::now()),
            Heard::Stop => {}
        }
    }

    fn ask_for_machines(&self, round: Option<u64>) {
        if let Some(round) = round {
            (self.gather)(round);
        }
    }

    /// Send the report of the machines gathered, if it is still due.
    fn report(&mut self, gathered: &Gathered) {
        let Some(collector) = self.collector else { return };
        // Withdrawn already: hearing so, next, ends it.
        if !self.shared.still_allows(self.given) || !self.reporter.gathered(gathered.round, UtcDay::today()) {
            return;
        }
        // An install that can't be kept is never reported: it would be
        // another at every start.
        match self.saved_with(gathered) {
            Ok(saved) => self.send(collector, gathered, &saved),
            Err(_) => self.reporter.failed(gathered.round, Instant::now()),
        }
    }

    /// `usage.json`, made if there was none, with what the machines told.
    fn saved_with(&self, gathered: &Gathered) -> std::io::Result<Saved> {
        let there = self.file.read_or_make()?;
        let mut saved = there.clone();
        saved.learn(&gathered.machines, gathered.complete);
        if saved != there {
            self.file.update(&saved)?;
        }
        Ok(saved)
    }

    fn send(&mut self, collector: Collector, gathered: &Gathered, saved: &Saved) {
        let report = Report::of(saved, Version::parse(app_version()), &gathered.machines);
        let (round, install, answers) = (gathered.round, saved.install().to_string(), self.answers.clone());
        let (shared, given) = (self.shared.clone(), self.given);
        let started = std::thread::Builder::new().name("yori-app-usage-send".into()).spawn(move || {
            let accepted = collector.send(&report, move || shared.still_allows(given));
            // Nobody to tell once the app is quitting.
            let _ = answers.send(Heard::Sent { round, install, accepted });
        });
        if started.is_err() {
            self.reporter.failed(round, Instant::now());
        }
    }
}

#[cfg(test)]
mod tests;
