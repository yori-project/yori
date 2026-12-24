//! A card's "Reach from anywhere" (the
//! `RelayToggle` board): what
//! its switch shows and says for each machine, turning the relay on or off
//! through that machine's client (the home decides first, then the
//! machine: D27), and the warning a machine only its relay reaches gets
//! instead. What a card shows comes from the home's listing
//! (`yori_client::MachineRelay`) and the machine's reach; nothing here
//! works out whether the relay may go off: `relay_only` is the daemon's.

use super::super::{Effect, Workspace};
use super::CardLine;
use crate::language::Languages;
use crate::language::Said;
use crate::language::Theirs;
use crate::model::machines::{MachineId, MachineView};
use crate::model::no_relay::no_relay;

/// A card's switch, where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    /// It shows on.
    pub on: bool,
    /// A click does something (asks, or warns): not while the machine
    /// can't be asked, nor for one that uses no relay.
    pub enabled: bool,
    /// What it is called to a screen reader, and its tooltip.
    pub label: String,
}

/// What a card's "Reach from anywhere" shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayRow {
    /// None for a machine this home is only a member of: only an owner
    /// turns it on or off.
    pub switch: Option<Switch>,
    /// The words under "Reach from anywhere".
    pub help: String,
    /// Only its relay reaches it: the card is ringed in amber, its words
    /// brighter, and a click warns rather than asks.
    pub warns: bool,
}

/// What a card says of its last change of the relay, under its switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayNote {
    /// Asked, not answered yet.
    Asking,
    /// Done, or refused, in words.
    Said(CardLine),
}

/// The words for each machine.
pub fn relay_row(m: &MachineView) -> RelayRow {
    let name = &m.name;
    let on = m.relay_at().is_some_and(|r| r.on);
    let label = format!("Reach {name} from anywhere, through its relay");
    if m.is_shared() {
        let help = match on {
            true => format!("On, through {name}’s relay. Only an owner of {name} turns it on or off."),
            false => format!("Off: dialed only at its addresses. Only an owner of {name} turns it on or off."),
        };
        return RelayRow { switch: None, help, warns: false };
    }
    let Some(relay) = m.relay_at() else {
        let label = format!("Reach {name} from anywhere (not available: {name} has no relay)");
        let help = match m.relay.as_ref().and_then(|told| told.as_ref().err()) {
            Some(why) => format!(
                "{}, so it’s dialed only at its addresses.",
                Languages::english(&no_relay(Theirs::name(name), *why).into())
            ),
            None => format!("{name} has told this home of no relay, so it’s dialed only at its addresses."),
        };
        return RelayRow { switch: Some(Switch { on: false, enabled: false, label }), help, warns: false };
    };
    if relay.relay_only {
        let help = format!(
            "Only its relay reaches it from here: this home has no address for {name}. Turning this off would lose it."
        );
        return RelayRow { switch: Some(Switch { on: true, enabled: true, label }), help, warns: true };
    }
    if !m.reach.answers() {
        let label = format!("Reach {name} from anywhere (not available while {name} is offline)");
        let state = if on { "On" } else { "Off" };
        let help = format!("{state}. It can be changed only while {name} answers: {name} is asked first.");
        return RelayRow { switch: Some(Switch { on, enabled: false, label }), help, warns: false };
    }
    let at = m.addresses.first().map_or("its addresses", String::as_str);
    let help = match on {
        true => format!(
            "On: it waits at its relay, {}, for this device, and this home dials it there as well as at {at}. It \
             still goes direct when it can.",
            relay.shown
        ),
        false => format!("Off: dialed only at {at}. Away from its network, this device can’t reach it."),
    };
    RelayRow { switch: Some(Switch { on, enabled: true, label }), help, warns: false }
}

/// What a card says once its machine's relay was turned `on` (or off).
fn done(m: &MachineView, on: bool) -> String {
    match (on, m.relay_at()) {
        (true, Some(relay)) => format!("✓ {} is dialed through its relay {} as well from now on", m.name, relay.shown),
        (true, None) => format!("✓ {} is dialed through its relay as well from now on", m.name),
        (false, _) => format!("✓ {} is dialed only at its addresses from now on", m.name),
    }
}

impl Workspace {
    /// A click on `machine`'s switch: the relay turned the other way,
    /// through its client, or for a machine only its relay reaches, the
    /// warning. Nothing for a switch that is off or a card asking already.
    pub fn press_relay(&mut self, machine: &MachineId) -> Result<(), Said> {
        let m = self.machines.get(machine).ok_or("that machine is no longer dialed")?;
        let row = relay_row(m);
        let Some(switch) = row.switch.filter(|s| s.enabled) else { return Ok(()) };
        if row.warns {
            self.machine_settings.relay_warning = Some(machine.clone());
            return Ok(());
        }
        let card = self.machine_settings.card(machine);
        if card.relay == Some(RelayNote::Asking) {
            return Ok(());
        }
        card.relay = Some(RelayNote::Asking);
        self.effects.push(Effect::SetRelay { machine: machine.clone(), on: !switch.on });
        Ok(())
    }

    /// The warning closed: the relay stays on ("Keep it on").
    pub fn keep_relay_on(&mut self) {
        self.machine_settings.relay_warning = None;
    }

    /// How turning `machine`'s relay `on` (or off) went: the home's
    /// listing, which every client hears, moves its switch.
    pub fn on_relay_set(&mut self, machine: &MachineId, on: bool, result: Result<(), String>) {
        let note = match (result, self.machines.get(machine)) {
            (Ok(()), Some(m)) => CardLine::done(done(m, on)),
            (Ok(()), None) => None,
            (Err(why), _) => CardLine::refused(why),
        };
        self.machine_settings.card(machine).relay = note.map(RelayNote::Said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::machines::{Kind, Reach};
    use std::time::Duration;
    use yori_client::{MachineRelay, NoRelay};

    type Told = Option<Result<MachineRelay, NoRelay>>;

    fn machine(name: &str, relay: Told, reach: Reach) -> MachineView {
        let id = MachineId::new(format!("{name:0>16}"));
        let mut m = MachineView::cached(id, name.into(), false, Vec::new(), None);
        m.addresses = vec!["192.168.1.24".into()];
        m.relay = relay;
        m.reach = reach;
        m
    }

    fn relay(on: bool, relay_only: bool) -> Told {
        Some(Ok(MachineRelay { shown: "relay.example.org".into(), on, relay_only }))
    }

    fn answering() -> Reach {
        Reach::online(Duration::from_millis(2))
    }

    #[test]
    fn an_owner_s_answering_machine_turns_its_relay_either_way() {
        let on = relay_row(&machine("studio-mini", relay(true, false), answering()));
        assert_eq!(on.switch.as_ref().map(|s| (s.on, s.enabled)), Some((true, true)));
        assert_eq!(
            on.help,
            "On: it waits at its relay, relay.example.org, for this device, and this home dials it there as well as \
             at 192.168.1.24. It still goes direct when it can."
        );
        let off = relay_row(&machine("studio-mini", relay(false, false), answering()));
        assert_eq!(off.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, true)));
        assert_eq!(off.help, "Off: dialed only at 192.168.1.24. Away from its network, this device can’t reach it.");
        assert_eq!(off.switch.unwrap().label, "Reach studio-mini from anywhere, through its relay");
        assert!(!on.warns && !off.warns);
    }

    #[test]
    fn a_machine_only_its_relay_reaches_shows_on_and_warns() {
        let only = relay_row(&machine("travel-air", relay(true, true), answering()));
        assert!(only.warns);
        assert_eq!(only.switch.map(|s| (s.on, s.enabled)), Some((true, true)));
        assert!(only.help.starts_with("Only its relay reaches it from here: this home has no address for travel-air."));
        // Even while it doesn't answer: it is never turned off from here.
        assert!(relay_row(&machine("travel-air", relay(true, true), Reach::NotChecked)).warns);
    }

    #[test]
    fn a_machine_that_uses_no_relay_or_doesn_t_answer_has_its_switch_off_saying_why() {
        let none = relay_row(&machine("lab-pi", Some(Err(NoRelay::Off)), answering()));
        assert_eq!(none.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, false)));
        assert_eq!(
            none.help,
            "lab-pi uses no relay (network.relay is \"off\" there), so it’s dialed only at its addresses."
        );
        // Left at the hosted relay, which has no name yet: told as no relay.
        let unnamed = relay_row(&machine("lab-pi", Some(Err(NoRelay::Unnamed)), answering()));
        assert_eq!(unnamed.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, false)));
        assert!(
            unnamed.help.starts_with("lab-pi has no relay yet: Yori's hosted relay has no name yet"),
            "{unnamed:?}"
        );
        assert!(unnamed.help.ends_with(", so it’s dialed only at its addresses."), "{unnamed:?}");
        let untold = relay_row(&machine("lab-pi", None, answering()));
        assert_eq!(untold.help, "lab-pi has told this home of no relay, so it’s dialed only at its addresses.");
        let offline = Reach::Offline { why: String::new(), silent: true, last_seen: None };
        let nas = relay_row(&machine("nas", relay(false, false), offline));
        assert_eq!(nas.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, false)));
        assert_eq!(nas.help, "Off. It can be changed only while nas answers: nas is asked first.");
        assert_eq!(nas.switch.unwrap().label, "Reach nas from anywhere (not available while nas is offline)");
    }

    #[test]
    fn a_member_has_no_switch_only_an_owner_turns_it() {
        let mut kai = machine("kai-box", relay(true, false), answering());
        kai.kind = Kind::Shared(Vec::new());
        let row = relay_row(&kai);
        assert!(row.switch.is_none());
        assert_eq!(row.help, "On, through kai-box’s relay. Only an owner of kai-box turns it on or off.");
    }
}
