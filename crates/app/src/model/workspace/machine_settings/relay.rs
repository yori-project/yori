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
use crate::language::Message;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{machines, refusals};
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
    pub label: Said,
}

/// What a card's "Reach from anywhere" shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayRow {
    /// None for a machine this home is only a member of: only an owner
    /// turns it on or off.
    pub switch: Option<Switch>,
    /// The words under "Reach from anywhere".
    pub help: Said,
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
    let name = || Theirs::name(&m.name);
    let on = m.relay_at().is_some_and(|r| r.on);
    if m.is_shared() {
        let help = if on { machines::shared_relay_on(name()) } else { machines::shared_relay_off(name()) };
        return RelayRow { switch: None, help: help.into(), warns: false };
    }
    let switch = |on, enabled| Some(Switch { on, enabled, label: machines::reach(name()).into() });
    let Some(relay) = m.relay_at() else {
        let why = match m.relay.as_ref().and_then(|told| told.as_ref().err()) {
            Some(why) => no_relay(name(), *why),
            None => machines::no_relay_told(name()),
        };
        return RelayRow { switch: switch(false, false), help: machines::relay_none(why).into(), warns: false };
    };
    if relay.relay_only {
        return RelayRow { switch: switch(true, true), help: machines::relay_only(name()).into(), warns: true };
    }
    if !m.reach.answers() {
        return RelayRow { switch: switch(on, false), help: machines::relay_offline(name()).into(), warns: false };
    }
    let at = m.addresses.first().map_or_else(|| machines::its_addresses().into(), |a| Theirs::address(a).into());
    let help = help_while_reached(on.then_some(relay.shown.as_str()), at);
    RelayRow { switch: switch(on, true), help: help.into(), warns: false }
}

/// What a machine that answers at `at` says: on, at the relay it waits at
/// (`relay`), or off.
fn help_while_reached(relay: Option<&str>, at: Said) -> Message {
    match relay {
        Some(relay) => machines::relay_on(Theirs::address(relay), at),
        None => machines::relay_off(at),
    }
}

/// What a card says once its machine's relay was turned `on` (or off).
fn done(m: &MachineView, on: bool) -> Message {
    let name = Theirs::name(&m.name);
    if on { machines::relay_turned_on(name) } else { machines::relay_turned_off(name) }
}

impl Workspace {
    /// A click on `machine`'s switch: the relay turned the other way,
    /// through its client, or for a machine only its relay reaches, the
    /// warning. Nothing for a switch that is off or a card asking already.
    pub fn press_relay(&mut self, machine: &MachineId) -> Result<(), Said> {
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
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
    pub fn on_relay_set(&mut self, machine: &MachineId, on: bool, result: Result<(), Said>) {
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
            on.help.in_english(),
            "On: it waits at its relay, relay.example.org, for this device, and this home dials it there as well as \
             at 192.168.1.24. It still goes direct when it can."
        );
        let off = relay_row(&machine("studio-mini", relay(false, false), answering()));
        assert_eq!(off.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, true)));
        assert_eq!(
            off.help.in_english(),
            "Off: dialed only at 192.168.1.24. Away from its network, this device can’t reach it."
        );
        assert_eq!(off.switch.unwrap().label.in_english(), "Reach studio-mini from anywhere, through its relay");
        assert!(!on.warns && !off.warns);
    }

    #[test]
    fn a_machine_only_its_relay_reaches_shows_on_and_warns() {
        let only = relay_row(&machine("travel-air", relay(true, true), answering()));
        assert!(only.warns);
        assert_eq!(only.switch.map(|s| (s.on, s.enabled)), Some((true, true)));
        assert!(
            only.help
                .in_english()
                .starts_with("Only its relay reaches it from here: this home has no address for travel-air.")
        );
        // Even while it doesn't answer: it is never turned off from here.
        assert!(relay_row(&machine("travel-air", relay(true, true), Reach::NotChecked)).warns);
    }

    #[test]
    fn a_machine_that_uses_no_relay_or_doesn_t_answer_has_its_switch_off_saying_why() {
        let none = relay_row(&machine("lab-pi", Some(Err(NoRelay::Off)), answering()));
        assert_eq!(none.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, false)));
        assert_eq!(
            none.help.in_english(),
            "lab-pi uses no relay (network.relay is \"off\" there), so it’s dialed only at its addresses."
        );
        // Left at the hosted relay, which has no name yet: told as no relay.
        let unnamed = relay_row(&machine("lab-pi", Some(Err(NoRelay::Unnamed)), answering()));
        assert_eq!(unnamed.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, false)));
        assert!(
            unnamed.help.in_english().starts_with("lab-pi has no relay yet: Yori's hosted relay has no name yet"),
            "{unnamed:?}"
        );
        assert!(unnamed.help.in_english().ends_with(", so it’s dialed only at its addresses."), "{unnamed:?}");
        let untold = relay_row(&machine("lab-pi", None, answering()));
        assert_eq!(
            untold.help.in_english(),
            "lab-pi has told this home of no relay, so it’s dialed only at its addresses."
        );
        let offline = Reach::Offline { why: String::new(), silent: true, last_seen: None };
        let nas = relay_row(&machine("nas", relay(false, false), offline));
        assert_eq!(nas.switch.as_ref().map(|s| (s.on, s.enabled)), Some((false, false)));
        assert_eq!(nas.help.in_english(), "It can be changed only while nas answers: nas is asked first.");
    }

    #[test]
    fn a_member_has_no_switch_only_an_owner_turns_it() {
        let mut kai = machine("kai-box", relay(true, false), answering());
        kai.kind = Kind::Shared(Vec::new());
        let row = relay_row(&kai);
        assert!(row.switch.is_none());
        assert_eq!(row.help.in_english(), "On, through kai-box’s relay. Only an owner of kai-box turns it on or off.");
    }
}
