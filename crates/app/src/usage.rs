//! The anonymous daily usage report (`docs/designs/usage-report.md`): on
//! each UTC day the app is used, one small report of the machines the person
//! owns, how many sessions each has, and the system and release of Yori the
//! app and each run, under random IDs, unless turned off.
//!
//! A thread of its own keeps `usage.json`, the waits and the answers, and
//! each send is on another, so the window never waits on the disk or the
//! network and quitting waits for neither. The window only says when the
//! app is used and gathers the machines when asked to.

mod collector;
mod consent;
mod reporter;
mod saved;
mod sent_report;
mod utc_day;
mod worker;

use crate::model::settings::UsageReports;
use crate::model::workspace::usage::Gathered;
use collector::Collector;
use consent::SharedConsent;
use std::path::PathBuf;
use std::sync::mpsc;
use utc_day::UtcDay;
use worker::{Heard, Worker};

/// The window's end of the reporting.
pub struct Usage {
    /// Its thread; `None` where it couldn't start: nothing is ever sent.
    worker: Option<mpsc::Sender<Heard>>,
    consent: SharedConsent,
    /// The write that turns reports off, until it is done or has failed: the
    /// file as it was before doesn't turn them on again.
    turning_off: Option<u64>,
    /// Whether this build has a collector to report to.
    reports: bool,
    /// The day the thread was last told the app is used.
    used: Option<UtcDay>,
}

impl Usage {
    /// Start the thread, which keeps `file` and asks for the machines
    /// through `gather`, with the round to gather them for.
    pub fn start(file: PathBuf, consent: UsageReports, gather: impl Fn(u64) + Send + 'static) -> Usage {
        Usage::reporting_to(Collector::of_this_build(), file, consent, gather)
    }

    fn reporting_to(
        collector: Option<Collector>,
        file: PathBuf,
        consent: UsageReports,
        gather: impl Fn(u64) + Send + 'static,
    ) -> Usage {
        let reports = collector.is_some();
        let (tell, heard) = mpsc::channel();
        let consent = SharedConsent::new(consent);
        let worker = Worker::new(collector, file, consent.clone(), tell.clone(), Box::new(gather));
        let started = std::thread::Builder::new().name("yori-app-usage".into()).spawn(move || worker.run(&heard));
        let worker = started.is_ok().then_some(tell);
        let usage = Usage { worker, consent, turning_off: None, reports, used: None };
        usage.tell(Heard::Consent(usage.consent.now()));
        usage
    }

    /// The setting as the file now has it. While it is off nothing is kept,
    /// and a wait or a send under way comes to nothing.
    pub fn follow(&mut self, setting: UsageReports) {
        if self.turning_off.is_none() || setting == UsageReports::Off {
            self.set_consent(setting);
        }
    }

    /// The person turned reports off: from now, saved or not.
    pub fn turn_off(&mut self) {
        self.set_consent(UsageReports::Off);
    }

    /// Turning reports off is being saved, by write `id`.
    pub fn turning_off_by(&mut self, id: u64) {
        self.turning_off = Some(id);
    }

    /// Write `id` is done, or failed.
    pub fn written(&mut self, id: u64) {
        self.turning_off.take_if(|turning_off| *turning_off == id);
    }

    fn set_consent(&mut self, setting: UsageReports) {
        if let Some(consent) = self.consent.change(setting) {
            self.used = None;
            self.tell(Heard::Consent(consent));
        }
    }

    /// Whether machines may be gathered for a report.
    pub fn is_on(&self) -> bool {
        self.reports && self.consent.now().setting == UsageReports::On
    }

    /// The person pressed a key or clicked: the first of a UTC day makes a
    /// report due.
    pub fn note_use(&mut self) {
        if !self.is_on() {
            return;
        }
        let today = UtcDay::today();
        if self.used != Some(today) {
            self.used = Some(today);
            self.tell(Heard::Used(today));
        }
    }

    /// The machines, as gathered.
    pub fn machines_gathered(&self, gathered: Gathered) {
        self.tell(Heard::Gathered(gathered));
    }

    fn tell(&self, heard: Heard) {
        if let Some(worker) = &self.worker {
            // A thread that ended reports nothing more: nothing to say.
            let _ = worker.send(heard);
        }
    }
}

impl Drop for Usage {
    /// The thread ends by itself, never waited for: quitting is never held
    /// up by a report.
    fn drop(&mut self) {
        self.tell(Heard::Stop);
    }
}

#[cfg(test)]
mod tests;
