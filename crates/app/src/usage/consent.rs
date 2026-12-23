//! Whether reports may be sent, as the window last knew it: shared with the
//! reporting threads outside their queue, so a report being made ready when
//! it is withdrawn is never sent.

use crate::model::settings::UsageReports;
use std::sync::{Arc, Mutex, PoisonError};

/// The setting from one change of it to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Consent {
    /// The setting.
    pub setting: UsageReports,
    /// How often it had changed: off and on again isn't the same consent.
    changes: u64,
}

/// The consent now, in every thread's hands.
#[derive(Debug, Clone)]
pub(super) struct SharedConsent(Arc<Mutex<Consent>>);

impl SharedConsent {
    pub fn new(setting: UsageReports) -> SharedConsent {
        SharedConsent(Arc::new(Mutex::new(Consent { setting, changes: 0 })))
    }

    /// As it is now.
    pub fn now(&self) -> Consent {
        // One number and a word: never left half written.
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The setting is now `setting`: the consent from here on, if that is a
    /// change.
    pub fn change(&self, setting: UsageReports) -> Option<Consent> {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if now.setting == setting {
            return None;
        }
        *now = Consent { setting, changes: now.changes + 1 };
        Some(*now)
    }

    /// Whether `given` allowed reports, and has not changed since.
    pub fn still_allows(&self, given: Consent) -> bool {
        given.setting == UsageReports::On && self.now() == given
    }
}
