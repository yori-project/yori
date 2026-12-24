//! Listings held aside for a test: while a test holds a machine's listing,
//! the latest one heard waits here and nothing of it is taken in, so a test
//! can have the app hear an answer before the listing behind it. Only an
//! app a test started holds any.

use super::super::machines::MachineId;
use super::Workspace;
use crate::language::Said;
use std::collections::BTreeMap;
use yori_client::Session;

/// Whether listings can be held, and those that are.
#[derive(Debug, Default)]
pub(super) enum HeldListings {
    /// An app a person started: nothing is ever held.
    #[default]
    Never,
    /// An app a test started: each machine whose listing is held, with
    /// the latest heard meanwhile.
    ForATest(BTreeMap<MachineId, Option<Vec<Session>>>),
}

impl HeldListings {
    /// `machine` listed `sessions`: kept aside while it is held (`None`),
    /// else handed back to take in.
    pub fn hold_back(&mut self, machine: &MachineId, sessions: Vec<Session>) -> Option<Vec<Session>> {
        let HeldListings::ForATest(held) = self else { return Some(sessions) };
        match held.get_mut(machine) {
            Some(latest) => {
                *latest = Some(sessions);
                None
            }
            None => Some(sessions),
        }
    }

    /// Machine `machine` was forgotten: its listings are held no more.
    pub fn forget_machine(&mut self, machine: &MachineId) {
        if let HeldListings::ForATest(held) = self {
            held.remove(machine);
        }
    }

    /// The listings held, in an app a test started.
    fn for_a_test(&mut self) -> Result<&mut BTreeMap<MachineId, Option<Vec<Session>>>, Said> {
        match self {
            HeldListings::ForATest(held) => Ok(held),
            HeldListings::Never => {
                Err(Said::AsSent("holding a listing is for tests: this app wasn't started by one".into()))
            }
        }
    }
}

impl Workspace {
    /// This app was started by a test: its listings can be held
    /// ([`Self::hold_listing`]).
    pub fn started_by_a_test(&mut self) {
        self.held_listings = HeldListings::ForATest(BTreeMap::new());
    }

    /// Hold machine `who`'s listings aside (a test's hook): none is taken
    /// in until [`Self::take_listing`]. Refused in an app a person started.
    pub fn hold_listing(&mut self, who: &str) -> Result<(), Said> {
        let machine = self.machines.find(who)?.id.clone();
        self.held_listings.for_a_test()?.entry(machine).or_insert(None);
        Ok(())
    }

    /// Take in the latest listing held for machine `who`, if one came, and
    /// hold its listings no more.
    pub fn take_listing(&mut self, who: &str) -> Result<(), Said> {
        let machine = self.machines.find(who)?.id.clone();
        let Some(held) = self.held_listings.for_a_test()?.remove(&machine) else {
            return Err(Said::AsSent(format!("{who}'s listing isn't held")));
        };
        if let Some(sessions) = held {
            self.on_machine_sessions(&machine, sessions);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::end_question::tests::{kai, one_watched, watched_by};
    use super::super::tests::{dialed, kai_gives, listed_again, structured, with_machines};
    use crate::language::InEnglish;
    use crate::model::commands::Command;

    #[test]
    fn a_forgotten_machines_listings_are_held_no_more() {
        let (mut w, build, _) = with_machines();
        w.started_by_a_test();
        w.hold_listing("build").unwrap();
        w.on_machines(vec![dialed("kai-box", 4, kai_gives())]);
        w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
        w.on_machine_sessions(&build, vec![structured("deploy", &["d-1"], &[])]);
        assert_eq!(w.sessions_of(&build).len(), 1, "taken in at once");
    }

    #[test]
    fn an_app_a_person_started_holds_no_listing() {
        let (mut w, _, t) = one_watched();
        let here = w.machines.local_id().as_str().to_string();
        let refused = Err("holding a listing is for tests: this app wasn't started by one".to_string());
        assert_eq!(w.hold_listing(&here).in_english(), refused);
        assert_eq!(w.take_listing(&here).in_english(), refused);
        watched_by(&mut w, &t, &[]);
        assert_eq!(w.local_sessions()[0].terminals[0].watchers, vec![], "taken in at once");
    }

    #[test]
    fn a_held_listing_is_taken_in_only_when_taken() {
        let (mut w, _, t) = one_watched();
        w.started_by_a_test();
        w.run(Command::ClosePane, &[]).unwrap();
        let text = |w: &super::super::tests::T| w.win().prompt.as_ref().map(|p| p.text.clone());
        let here = w.machines.local_id().as_str().to_string();
        w.hold_listing(&here).unwrap();
        watched_by(&mut w, &t, &[]);
        assert_eq!(text(&w).in_english().as_deref(), Some("kai is watching: end it for everyone?"), "held aside");
        assert_eq!(w.local_sessions()[0].terminals[0].watchers, vec![kai()]);
        w.take_listing(&here).unwrap();
        assert_eq!(text(&w).in_english().as_deref(), Some("Nobody else is watching now: end it?"));
        // Taken, it is held no more; taking again says so.
        let again = listed_again(w.local_sessions());
        w.on_sessions(again);
        assert_eq!(w.take_listing(&here).in_english(), Err(format!("{here}'s listing isn't held")));
        assert!(w.hold_listing("nowhere").is_err());
    }
}
