//! The window's part in the usage report: saying when the person uses the
//! app, gathering the machines a report counts, and the privacy policy the
//! setting links to. Its own module as the one place the window touches
//! the reporting.

use super::App;
use super::event_loop::send;
use super::ime::Source;
use super::input::KeyPress;
use super::user_event::UserEvent;
use crate::model::machines::MachineId;
use crate::model::settings::Settings;
use crate::model::workspace::usage::Gathering;
use crate::paths::Paths;
use crate::usage::Usage;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use winit::event_loop::EventLoopProxy;
use yori_client::UsageFacts;
use yori_vt::KeyAction;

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

    /// Machine `machine` answered with `facts`.
    pub fn answered(&mut self, machine: &MachineId, facts: UsageFacts) {
        if let Some(gathering) = &mut self.gathering {
            gathering.answered(machine, facts);
        }
    }
}

impl Source {
    /// Whether input from here is the person using the app. The automation
    /// socket's is a program's, but for a harness build, whose people have
    /// no other hands.
    fn is_a_person(self, harness: bool) -> bool {
        self == Source::Native || harness
    }
}

impl App {
    /// The app was used through `source`. Said once what was pressed has
    /// done its work: a press that turns reports off is never reported.
    pub(super) fn note_use(&mut self, source: Source) {
        if source.is_a_person(cfg!(feature = "harness")) {
            self.reporting.usage.note_use();
        }
    }

    /// `press` from `source`: a new one, not a repeat, is use.
    pub(super) fn key_from(&mut self, source: Source, press: KeyPress) {
        let new = press.action == KeyAction::Press;
        self.key(press);
        if new {
            self.note_use(source);
        }
    }

    /// `button` going down, from `source`: always use.
    pub(super) fn pointer_down_from(&mut self, source: Source, button: yori_vt::MouseButton, shift: bool) {
        self.pointer_down(button, shift);
        self.note_use(source);
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_at_the_automation_socket_isnt_a_person_but_in_the_harness() {
        assert!(Source::Native.is_a_person(false));
        assert!(!Source::Automation.is_a_person(false));
        assert!(Source::Automation.is_a_person(true));
    }
}
