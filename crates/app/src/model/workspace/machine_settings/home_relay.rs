//! Editing a machine's own `network.relay` setting live from Settings → Machines
//! (both this machine and owned remote machines) and resetting it to Yori's
//! default hosted relays.

use super::super::{Effect, Workspace};
use super::card_fields::Applied;
use super::{CardField, CardLine};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{machines, refusals, settings};
use crate::model::machines::{Kind, MachineId, MachineView};
use yori_client::{HomeRelay, NoRelay};

impl Workspace {
    /// Update `machine`'s home relay as its daemon told this app directly.
    /// For this machine, also keeps `machines.this_relay` current so every
    /// consumer sees live changes without restarting.
    pub fn on_home_relay(&mut self, machine: &MachineId, relay: Option<Result<HomeRelay, NoRelay>>) {
        if let Some(m) = self.machines.get_mut(machine) {
            m.home_relay = relay.clone();
        }
        if machine == self.machines.local_id() {
            self.machines.this_relay = relay.and_then(|told| match told {
                Ok(home) => yori_client::read_key_address(&home.address).ok().map(Ok),
                Err(why) => Some(Err(why)),
            });
        }
    }

    /// Whether `m`'s `network.relay` setting can be edited from here, or why not.
    pub fn can_edit_home_relay(&self, m: &MachineView) -> Result<(), Said> {
        if m.is_shared() {
            return Err(refusals::only_owner_sets_relay(Theirs::name(&m.name)).into());
        }
        if m.kind != Kind::Local && !m.reach.answers() {
            return Err(refusals::relay_needs_it(Theirs::name(&m.name)).into());
        }
        Ok(())
    }

    /// Whether `m` currently has a custom `network.relay` setting (either a
    /// custom relay address or `"off"`), so "Reset to default" is meaningful.
    pub fn home_relay_is_custom(&self, m: &MachineView) -> bool {
        match &m.home_relay {
            Some(Ok(home)) => home.custom,
            Some(Err(NoRelay::Off)) => true,
            Some(Err(NoRelay::Unnamed)) | None => false,
        }
    }

    /// What the relay address field starts with when clicked: the custom
    /// setting if one is set, or empty when on Yori's default hosted relays so
    /// the user can type or paste a custom address right away.
    pub(super) fn home_relay_field_initial(&self, m: &MachineView) -> String {
        match &m.home_relay {
            Some(Ok(home)) if home.custom => home.relay.clone(),
            Some(Err(NoRelay::Off)) => "off".into(),
            _ => String::new(),
        }
    }

    /// Apply what was typed in `machine`'s relay field: empty resets to
    /// default (if custom), non-empty sets that relay or `"off"`.
    pub(super) fn apply_home_relay(&mut self, machine: &MachineId, typed: String) -> Result<Applied, Said> {
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        self.can_edit_home_relay(m)?;
        let relay = (!typed.is_empty()).then_some(typed);
        if is_unchanged(m, relay.as_deref()) {
            return Ok(Applied::Unchanged);
        }
        self.send_home_relay(machine, relay);
        Ok(Applied::Sent)
    }

    /// "Reset to default" beside a machine's relay field: removes
    /// `network.relay` from `config.toml` and resumes Yori's hosted relays.
    pub fn reset_home_relay(&mut self, machine: &MachineId) -> Result<(), Said> {
        self.uncopy();
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        self.can_edit_home_relay(m)?;
        if self
            .machine_settings
            .typing
            .as_ref()
            .is_some_and(|t| &t.machine == machine && t.field == CardField::RelayAddress)
        {
            self.machine_settings.typing = None;
        }
        self.send_home_relay(machine, None);
        Ok(())
    }

    /// The daemon answered a `SetHomeRelay` request (save or reset).
    pub fn on_home_relay_set(&mut self, machine: &MachineId, relay: Option<String>, result: Result<(), Said>) {
        let from_field = self
            .machine_settings
            .typing
            .as_ref()
            .is_some_and(|t| &t.machine == machine && t.field == CardField::RelayAddress && t.saving);
        if self.machines.get(machine).is_none() {
            if from_field {
                self.machine_settings.typing = None;
            }
            return;
        }
        let card = self.machine_settings.card(machine);
        card.home_relay_sending = false;
        match result {
            Ok(()) => {
                card.home_relay = CardLine::done(if relay.is_some() { settings::saved() } else { machines::reset() });
                if from_field {
                    self.machine_settings.typing = None;
                }
            }
            Err(why) => {
                card.home_relay = CardLine::refused(why);
                if from_field && let Some(t) = self.machine_settings.typing.as_mut() {
                    t.saving = false;
                }
            }
        }
    }

    fn send_home_relay(&mut self, machine: &MachineId, relay: Option<String>) {
        let card = self.machine_settings.card(machine);
        card.home_relay = None;
        card.home_relay_sending = true;
        self.effects.push(Effect::SetHomeRelay { machine: machine.clone(), relay });
    }
}

fn is_unchanged(m: &MachineView, requested: Option<&str>) -> bool {
    match (&m.home_relay, requested) {
        (Some(Ok(home)), None) => !home.custom,
        (Some(Err(NoRelay::Unnamed)), None) => true,
        (Some(Ok(home)), Some(next)) if home.custom => home.relay == next,
        (Some(Err(NoRelay::Off)), Some(next)) => next.eq_ignore_ascii_case("off"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::with_machines;
    use super::*;
    use crate::model::machines::Reach;

    #[test]
    fn home_relay_can_be_edited_and_reset_on_local_and_owned_online_machines() {
        let (mut w, build, kai) = with_machines();
        let local = w.machines.local_id().clone();
        w.take_effects();

        // Shared machines and offline owned machines cannot have their relay edited.
        assert!(w.type_in_card(&kai, CardField::RelayAddress).unwrap_err().in_english().contains("only an owner"));
        assert!(w.type_in_card(&build, CardField::RelayAddress).unwrap_err().in_english().contains("offline"));

        // Local starts on Yori's default hosted relay: clicking starts empty so the
        // user can type a custom address immediately, and Enter on empty is a no-op.
        let default_home = HomeRelay {
            relay: "35.214.93.24#sha256:00".into(),
            address: "y1:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa@35.214.93.24".into(),
            custom: false,
        };
        w.on_home_relay(&local, Some(Ok(default_home)));
        assert!(!w.home_relay_is_custom(w.machines.local()));
        w.type_in_card(&local, CardField::RelayAddress).unwrap();
        assert_eq!(w.machine_settings.typing.as_ref().unwrap().text, "");
        w.card_key(Some("enter"), "");
        assert!(w.take_effects().is_empty());

        // Typing a custom relay sends SetHomeRelay; refusal keeps the text to fix.
        w.type_in_card(&local, CardField::RelayAddress).unwrap();
        w.card_key(None, "relay.example.org:8443");
        w.card_key(Some("enter"), "");
        assert_eq!(
            w.take_effects(),
            [Effect::SetHomeRelay { machine: local.clone(), relay: Some("relay.example.org:8443".into()) }]
        );
        w.on_home_relay_set(&local, Some("relay.example.org:8443".into()), Err("must be a relay".into()));
        let typing = w.machine_settings.typing.as_ref().unwrap();
        assert!(!typing.saving && typing.text == "relay.example.org:8443");
        assert!(w.machine_settings.cards[&local].home_relay.as_ref().unwrap().refused);

        // Saving succeeds and closes the field; daemon pushes custom == true.
        w.card_key(Some("enter"), "");
        w.take_effects();
        w.on_home_relay_set(&local, Some("relay.example.org:8443".into()), Ok(()));
        assert!(w.machine_settings.typing.is_none());
        assert_eq!(w.machine_settings.cards[&local].home_relay, CardLine::done(settings::saved()));
        w.on_home_relay(
            &local,
            Some(Ok(HomeRelay {
                relay: "relay.example.org:8443".into(),
                address: "y1:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa@relay.example.org:8443".into(),
                custom: true,
            })),
        );
        assert!(w.home_relay_is_custom(w.machines.local()));

        // Reset to default sends relay: None and shows "Reset to default".
        w.reset_home_relay(&local).unwrap();
        assert_eq!(w.take_effects(), [Effect::SetHomeRelay { machine: local.clone(), relay: None }]);
        w.on_home_relay_set(&local, None, Ok(()));
        assert_eq!(w.machine_settings.cards[&local].home_relay, CardLine::done(machines::reset()));

        // Owned remote machine while online supports edit and reset too.
        w.machines.get_mut(&build).unwrap().reach = Reach::online(std::time::Duration::from_millis(4));
        w.on_home_relay(&build, Some(Err(NoRelay::Off)));
        assert!(w.home_relay_is_custom(w.machines.get(&build).unwrap()));
        w.type_in_card(&build, CardField::RelayAddress).unwrap();
        assert_eq!(w.machine_settings.typing.as_ref().unwrap().text, "off");
        w.reset_home_relay(&build).unwrap();
        assert!(w.machine_settings.typing.is_none());
        assert_eq!(w.take_effects(), [Effect::SetHomeRelay { machine: build, relay: None }]);
    }
}
