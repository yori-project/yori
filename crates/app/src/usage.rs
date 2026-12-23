//! The anonymous daily usage report (`docs/designs/usage-report.md`): on
//! each UTC day the app is used, one small report of how many machines the
//! person owns and how many sessions each has, under random IDs, unless
//! turned off.
//!
//! A thread of its own keeps `usage.json`, the waits and the answers, and
//! each send is on another, so the window never waits on the disk or the
//! network and quitting waits for neither. The window only says when the
//! app is used and gathers the machines when asked to.

mod collector;
mod reporter;
mod saved;
mod sent_report;
mod utc_day;
mod worker;

use crate::model::settings::UsageReports;
use crate::model::workspace::usage::Gathered;
use collector::Collector;
use std::path::PathBuf;
use std::sync::mpsc;
use utc_day::UtcDay;
use worker::{Heard, Worker};

/// The window's end of the reporting.
pub struct Usage {
    /// Its thread; `None` where it couldn't start: nothing is ever sent.
    worker: Option<mpsc::Sender<Heard>>,
    consent: UsageReports,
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
        let worker = Worker::new(collector, file, tell.clone(), Box::new(gather));
        let started = std::thread::Builder::new().name("yori-app-usage".into()).spawn(move || worker.run(&heard));
        let usage = Usage { worker: started.is_ok().then_some(tell), consent, reports, used: None };
        usage.tell(Heard::Consent(consent));
        usage
    }

    /// The setting as it now is. While it is off nothing is kept, and a
    /// wait or a send under way comes to nothing.
    pub fn set_consent(&mut self, consent: UsageReports) {
        if self.consent != consent {
            self.consent = consent;
            self.used = None;
            self.tell(Heard::Consent(consent));
        }
    }

    /// Whether machines may be gathered for a report.
    pub fn is_on(&self) -> bool {
        self.reports && self.consent == UsageReports::On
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
