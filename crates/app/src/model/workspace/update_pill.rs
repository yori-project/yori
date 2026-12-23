//! The sidebar's update pill: beside the settings
//! gear when a newer release is out than this machine runs, or a machine
//! this home owns runs older than this machine and can be updated from
//! here now (one that can't never holds the pill up: its sidebar row and
//! its card say so). A click runs "Update
//! all" (`update_all.rs`); the pill then says how far it is, and once
//! every machine has been tried offers **Reopen Yori**, with how many
//! weren't updated beside it, or says this machine's own update failed.
//!
//! Everything it says is worked out from what daemons told: the latest
//! release this machine's daemon noticed, each machine's version, and
//! how each update ended. Nothing is asked or timed here.

use super::Section;
use super::Workspace;
use super::update_all::Tried;
use crate::language::messages::{machines, words};
use crate::language::{Said, Theirs};
use crate::model::machines::MachineView;

/// What the pill shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pill {
    /// An update can be made.
    Offer {
        /// The newer release (`0.4.18`); none when only machines are behind.
        version: Option<String>,
        /// The servers a click would update after this machine, by name.
        servers: Vec<String>,
    },
    /// "Update all" runs.
    Updating {
        /// Which machine it is on, counted from 1.
        at: usize,
        /// Of how many.
        of: usize,
    },
    /// Every machine was tried and this one updated: reopen the app.
    Reopen {
        /// How many machines weren't updated.
        not_updated: usize,
    },
    /// This machine's own update failed; nothing else was updated.
    Failed,
}

impl Pill {
    /// As `state` says it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Pill::Offer { .. } => "offer",
            Pill::Updating { .. } => "updating",
            Pill::Reopen { .. } => "reopen",
            Pill::Failed => "failed",
        }
    }

    /// Its words.
    pub fn words(&self) -> Said {
        match self {
            Pill::Offer { version: Some(v), .. } => machines::update_to(Theirs::release(v)),
            Pill::Offer { version: None, .. } => machines::update(),
            Pill::Updating { at, of } => machines::updating_of(Theirs::number(at), Theirs::number(of)),
            Pill::Reopen { .. } => machines::reopen(),
            Pill::Failed => machines::update_failed(),
        }
        .into()
    }

    /// What pointing at it says: what a click does.
    pub fn tooltip(&self) -> Said {
        match self {
            Pill::Offer { version, servers } => {
                let latest = || machines::the_latest_release().into();
                let to: Said = version.as_ref().map_or_else(latest, |version| Theirs::release(version).into());
                match listed(servers) {
                    Some(servers) => machines::then(machines::updates_this_to(to), servers),
                    None => machines::updates_this_to(to),
                }
            }
            Pill::Updating { of: 1, .. } => machines::updating_this(),
            Pill::Updating { of, .. } => machines::then(machines::updating_this(), machines::servers(*of as u64 - 1)),
            Pill::Reopen { .. } => machines::reopens(),
            Pill::Failed => machines::failed_see_settings(),
        }
        .into()
    }

    /// The words beside it, a link to Settings → General: how many machines
    /// weren't updated, when any wasn't.
    pub fn beside(&self) -> Option<Said> {
        match self {
            Pill::Reopen { not_updated } if *not_updated > 0 => Some(machines::not_updated(*not_updated as u64).into()),
            _ => None,
        }
    }

    /// Whether a click does anything: not while it updates.
    pub fn clickable(&self) -> bool {
        !matches!(self, Pill::Updating { .. })
    }
}

/// What a click on the pill came to, for the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// Done here (an update started, Settings shown) or nothing to do.
    Handled,
    /// "Reopen Yori": the window saves the layout, starts the installed
    /// app and quits.
    Reopen,
}

/// The most servers a tooltip names before it counts the rest.
const NAMED: usize = 3;

/// "studio", "studio and build", "studio, build and ci", "studio, build,
/// ci and 2 more"; nothing for none.
fn listed(names: &[String]) -> Option<Said> {
    let (last, rest): (Said, _) = match names {
        [] => return None,
        [rest @ .., last] if names.len() <= NAMED => (Theirs::name(last).into(), rest),
        _ => (words::more((names.len() - NAMED) as u64).into(), &names[..NAMED]),
    };
    let named = rest.iter().map(|name| Said::from(Theirs::name(name)));
    Some(match named.reduce(|said, next| words::listed(said, next).into()) {
        Some(said) => words::and(said, last).into(),
        None => last,
    })
}

impl Workspace {
    /// The pill, if it shows: the last "Update all" while it runs and
    /// once it has ended, else what there is to update.
    pub fn update_pill(&self) -> Option<Pill> {
        if self.machines.remote_only {
            return None;
        }
        if let Some(run) = &self.machine_settings.run {
            return Some(match (&run.this, run.over()) {
                (Tried::NotUpdated(_), _) => Pill::Failed,
                (_, true) => Pill::Reopen { not_updated: run.not_updated().len() },
                (_, false) => Pill::Updating { at: run.position(), of: run.machines() },
            });
        }
        let this = self.machines.local();
        let runs = &this.build()?.release;
        let version =
            self.machine_settings.latest_release.clone().filter(|latest| yori_proto::release::is_newer(latest, runs));
        let others = || self.machines.owned().filter(|m| m.id != this.id);
        // The servers a click would try: Update all's rule.
        let updatable = || others().filter(|m| self.can_update_now(m).is_ok());
        let behind = |m: &MachineView| m.build().is_some_and(|b| yori_proto::release::is_newer(runs, &b.release));
        if version.is_none() && !updatable().any(behind) {
            return None;
        }
        let servers = updatable().map(|m| m.name.clone()).collect();
        Some(Pill::Offer { version, servers })
    }

    /// The newest signed release this machine's daemon told, or that it knows
    /// of none.
    pub fn on_latest_release(&mut self, latest: Option<String>) {
        self.machine_settings.latest_release = latest;
    }

    /// A click on the pill: an offer starts "Update all" (a
    /// refusal is said in the footer); a failure shows why in Settings →
    /// App and makes way for the offer again; "Reopen Yori" is the
    /// window's to do.
    pub fn press_update_pill(&mut self) -> Pressed {
        match self.update_pill() {
            Some(Pill::Offer { .. }) => {
                if let Err(why) = self.update_all() {
                    self.say(why);
                }
            }
            Some(Pill::Failed) => {
                self.machine_settings.run = None;
                self.show_how_updates_went();
            }
            Some(Pill::Reopen { .. }) => return Pressed::Reopen,
            Some(Pill::Updating { .. }) | None => {}
        }
        Pressed::Handled
    }

    /// Settings → General, which says how the last "Update all" went, with
    /// why for each machine that wasn't updated.
    pub fn show_how_updates_went(&mut self) {
        self.open_settings();
        self.show_section(Section::General);
    }

    /// The pill for `state` (`update_pill`): `shown`, its `state`
    /// (`offer`, `updating`, `reopen`, `failed`), `words`, `tooltip`, the
    /// `version` it offers, the machines a click `updates` by name (this
    /// machine first), `at` and `of` while it updates, how many were
    /// `not_updated` and the words `beside` it.
    pub fn update_pill_json(&self) -> serde_json::Value {
        use serde_json::json;
        let Some(pill) = self.update_pill() else {
            return json!({"shown": false, "state": null, "not_updated": 0});
        };
        let say = |said: &Said| self.languages.show(said).text().to_string();
        let mut said = json!({
            "shown": true,
            "state": pill.as_str(),
            "words": say(&pill.words()),
            "tooltip": say(&pill.tooltip()),
            "clickable": pill.clickable(),
            "beside": pill.beside().as_ref().map(say),
            "not_updated": 0,
        });
        match &pill {
            Pill::Offer { version, servers } => {
                let this = std::iter::once(self.machines.local().name.clone());
                said["version"] = json!(version);
                said["updates"] = json!(this.chain(servers.iter().cloned()).collect::<Vec<_>>());
            }
            Pill::Updating { at, of } => {
                said["at"] = json!(at);
                said["of"] = json!(of);
            }
            Pill::Reopen { not_updated } => said["not_updated"] = json!(not_updated),
            Pill::Failed => {}
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::super::Effect;
    use super::super::tests::{T, dialed, kai_gives, with_machines};
    use super::*;
    use crate::language::InEnglish as _;
    use crate::model::machines::{MachineId, Reach};

    /// A laptop on 0.4.17 whose daemon updates it when asked, owning
    /// build (reached, on 0.4.17, asked the same way) and dialing kai-box.
    fn laptop() -> (T, MachineId, MachineId) {
        let (mut w, build, _) = with_machines();
        let local = w.machines.local_id().clone();
        for (id, reach) in [(&local, Reach::Local), (&build, Reach::online(Default::default()))] {
            let m = w.machines.get_mut(id).unwrap();
            m.reach = reach;
            m.build_told
                .told(Some(crate::model::machines::tests_support::build("0.4.17+a1b2c3d")), std::time::UNIX_EPOCH);
        }
        w.take_effects();
        (w, local, build)
    }

    #[test]
    fn update_pill_offers_a_newer_release_and_says_what_a_click_updates() {
        let (mut w, _, _) = laptop();
        assert_eq!(w.update_pill(), None, "nothing told, nothing behind");
        assert_eq!(w.update_pill_json()["shown"], false);
        // The release this machine runs, or an older one: nothing to do.
        for told in ["0.4.17", "0.4.9", "not a version"] {
            w.on_latest_release(Some(told.into()));
            assert_eq!(w.update_pill(), None, "{told}");
        }
        w.on_latest_release(Some("0.4.18".into()));
        let pill = w.update_pill().unwrap();
        assert_eq!(pill.words().in_english(), "Update 0.4.18");
        assert_eq!(pill.tooltip().in_english(), "Updates this machine to 0.4.18, then build");
        let said = w.update_pill_json();
        assert_eq!((said["state"].as_str(), said["version"].as_str()), (Some("offer"), Some("0.4.18")));
        assert_eq!(said["updates"], serde_json::json!(["laptop", "build"]), "never kai-box: not this home's");
        // The daemon knows of none again (it restarted): no offer.
        w.on_latest_release(None);
        assert_eq!(w.update_pill(), None);
    }

    #[test]
    fn update_pill_says_update_alone_when_only_a_machine_is_behind() {
        let (mut w, _, build) = laptop();
        w.on_build(
            &build,
            Some(crate::model::machines::tests_support::build("0.4.16+a1b2c3d")),
            std::time::SystemTime::now(),
        );
        let pill = w.update_pill().unwrap();
        assert_eq!(pill.words().in_english(), "Update");
        assert_eq!(pill.tooltip().in_english(), "Updates this machine to the latest release, then build");
        // One that can't be updated from here now never shows it: not reached,
        // with no SSH address.
        w.machines.get_mut(&build).unwrap().reach = Reach::Connecting;
        assert_eq!(w.update_pill(), None);
        // With a newer release out the pill shows, and a click names no such machine.
        w.on_latest_release(Some("0.4.18".into()));
        assert_eq!(w.update_pill().unwrap().tooltip().in_english(), "Updates this machine to 0.4.18");
        w.on_latest_release(None);
        // Reached again, it shows.
        w.machines.get_mut(&build).unwrap().reach = Reach::online(Default::default());
        assert_eq!(w.update_pill().unwrap().words().in_english(), "Update");
        // A newer one isn't behind.
        w.on_build(
            &build,
            Some(crate::model::machines::tests_support::build("0.4.19+a1b2c3d")),
            std::time::SystemTime::now(),
        );
        assert_eq!(w.update_pill(), None);
    }

    #[test]
    fn a_click_updates_every_machine_saying_how_far_it_is_then_offers_to_reopen() {
        let (mut w, local, build) = laptop();
        w.on_latest_release(Some("0.4.18".into()));
        assert_eq!(w.press_update_pill(), Pressed::Handled);
        assert_eq!(w.take_effects(), [Effect::UpdateMachine { machine: local.clone(), version: None }]);
        let pill = w.update_pill().unwrap();
        assert_eq!((pill.words().in_english().as_str(), pill.clickable()), ("Updating 1 of 2…", false));
        // A click while it runs starts nothing.
        assert_eq!(w.press_update_pill(), Pressed::Handled);
        assert!(w.take_effects().is_empty());
        w.on_updated(&local, Ok("0.4.18+bbbbbbb".into()));
        assert!(
            w.take_effects()
                .contains(&Effect::UpdateMachine { machine: build.clone(), version: Some("0.4.18".into()) })
        );
        assert_eq!(w.update_pill().unwrap().words().in_english(), "Updating 2 of 2…");
        w.on_updated(&build, Ok("0.4.18+bbbbbbb".into()));
        let pill = w.update_pill().unwrap();
        assert_eq!((pill.words().in_english().as_str(), pill.beside()), ("Reopen Yori", None));
        assert_eq!(w.press_update_pill(), Pressed::Reopen);
        let said = w.machine_settings.all_said.clone().unwrap();
        assert!(!said.refused && said.text.in_english().contains("every server"), "{said:?}");
        // An update from a card afterwards changes nothing of it.
        w.update_machine(&build, super::super::Update::To(None)).unwrap();
        w.on_updated(&build, Err("no such release".into()));
        assert_eq!(w.update_pill().unwrap().words().in_english(), "Reopen Yori");
        assert_eq!(w.update_pill().unwrap().beside(), None);
    }

    #[test]
    fn machines_that_were_not_updated_are_counted_beside_reopen_and_settings_says_why() {
        let (mut w, local, build) = laptop();
        // A second server, never reached and with no SSH address: left out.
        let mut dialed_now = vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())];
        dialed_now.push(dialed("studio", 5, yori_client::Gives::Owner));
        w.on_machines(dialed_now);
        w.on_latest_release(Some("0.4.18".into()));
        w.press_update_pill();
        assert_eq!(w.update_pill().unwrap().words().in_english(), "Updating 1 of 2…", "studio can't be tried");
        w.on_updated(&local, Ok("0.4.18+bbbbbbb".into()));
        w.on_updated(&build, Err("no such release".into()));
        let pill = w.update_pill().unwrap();
        assert_eq!(
            (pill.words().in_english().as_str(), pill.beside().in_english().as_deref()),
            ("Reopen Yori", Some("2 not updated"))
        );
        assert_eq!(w.update_pill_json()["not_updated"], 2);
        let said = w.machine_settings.all_said.clone().unwrap();
        assert!(said.refused, "{said:?}");
        for why in ["studio isn't reached now", "build: no such release"] {
            assert!(said.text.in_english().contains(why), "{said:?}");
        }
        // The words beside it show Settings → General.
        w.show_how_updates_went();
        assert_eq!((w.settings_shown(), w.settings_section), (true, Section::General));
    }

    #[test]
    fn this_machines_update_failing_says_so_and_a_click_shows_why_then_offers_again() {
        let (mut w, local, _) = laptop();
        w.on_latest_release(Some("0.4.18".into()));
        w.press_update_pill();
        w.take_effects();
        w.on_updated(&local, Err("isn't signed by Yori's release key".into()));
        assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::UpdateMachine { .. })), "no server touched");
        let pill = w.update_pill().unwrap();
        assert_eq!((pill.words().in_english().as_str(), pill.as_str()), ("Update failed", "failed"));
        assert_eq!(w.press_update_pill(), Pressed::Handled);
        assert_eq!((w.settings_shown(), w.settings_section), (true, Section::General));
        assert!(
            w.machine_settings
                .all_said
                .clone()
                .unwrap()
                .text
                .in_english()
                .contains("isn't signed by Yori's release key")
        );
        assert_eq!(w.update_pill().unwrap().words().in_english(), "Update 0.4.18");
    }

    #[test]
    fn many_servers_are_named_up_to_three_then_counted() {
        let names = |n: usize| -> Vec<String> { (1..=n).map(|i| format!("s{i}")).collect() };
        assert_eq!(listed(&names(0)), None);
        assert_eq!(listed(&names(1)).unwrap().in_english(), "s1");
        assert_eq!(listed(&names(2)).unwrap().in_english(), "s1 and s2");
        assert_eq!(listed(&names(3)).unwrap().in_english(), "s1, s2 and s3");
        assert_eq!(listed(&names(5)).unwrap().in_english(), "s1, s2, s3 and 2 more");
    }
}
