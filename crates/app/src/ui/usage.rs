//! The window's part in the usage report: saying when the person uses the
//! app, gathering the machines a report counts, and the privacy policy the
//! setting links to. Its own module as the one place the window touches
//! the reporting.

use super::App;
use super::event_loop::send;
use super::user_event::UserEvent;
use crate::model::machines::MachineId;
use crate::model::settings::Settings;
use crate::model::workspace::usage::Gathering;
use crate::paths::Paths;
use crate::usage::Usage;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use winit::event_loop::EventLoopProxy;
use yori_client::UsageId;

/// What is sent, why, for how long it is kept and how to turn it off.
const PRIVACY_POLICY: &str = "https://github.com/yori-project/yori/blob/main/docs/PRIVACY.md";

/// The reporting, and the machines being gathered for a report while one
/// is due.
pub(super) struct Reporting {
    usage: Usage,
    gathering: Option<Gathering>,
}

impl Reporting {
    /// Started as `settings` have it, asking the window through `proxy`
    /// for the machines a report counts.
    pub fn start(proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>, paths: &Paths, settings: &Settings) -> Reporting {
        let usage = Usage::start(paths.usage(), settings.usage_reports, move |round| {
            send(&proxy, UserEvent::GatherUsage(round));
        });
        Reporting { usage, gathering: None }
    }

    /// The person pressed a key or clicked.
    pub fn note_use(&mut self) {
        self.usage.note_use();
    }

    /// The machines are needed for `round`: nothing is asked of any once
    /// the setting is off.
    pub fn gather(&mut self, round: u64) {
        self.gathering = self.usage.is_on().then(|| Gathering::new(round));
    }

    /// The settings are `settings`: a gathering under way ends with the
    /// consent it was for.
    pub fn follow(&mut self, settings: &Settings) {
        self.usage.follow(settings.usage_reports);
        if !self.usage.is_on() {
            self.gathering = None;
        }
    }

    /// The person turned reports off: from now, before that is saved.
    pub fn turn_off(&mut self) {
        self.usage.turn_off();
        self.gathering = None;
    }

    /// Turning reports off is being saved, by write `id`.
    pub fn turning_off_by(&mut self, id: u64) {
        self.usage.turning_off_by(id);
    }

    /// Write `id` of a setting is done, or failed.
    pub fn written(&mut self, id: u64) {
        self.usage.written(id);
    }

    /// Machine `machine` answered for its usage ID.
    pub fn answered(&mut self, machine: &MachineId, id: Option<UsageId>) {
        if let Some(gathering) = &mut self.gathering {
            gathering.answered(machine, id);
        }
    }
}

impl App {
    /// The gathering under way, brought up to date: when it next needs to
    /// be, by the clock.
    pub(super) fn usage_turn(&mut self, now: Instant) -> Option<Instant> {
        let gathering = self.reporting.gathering.as_mut()?;
        if let Some(gathered) = gathering.turn(&mut self.workspace, now) {
            self.reporting.usage.machines_gathered(gathered);
            self.reporting.gathering = None;
        }
        self.reporting.gathering.as_ref().and_then(Gathering::until)
    }

    /// The privacy policy, in the browser.
    pub(super) fn open_privacy_policy(&mut self) {
        self.links.open(PRIVACY_POLICY);
    }
}
