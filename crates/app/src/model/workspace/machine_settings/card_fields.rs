//! A card's fields: typing into the name, the SSH address and a port to
//! forward, applying what was typed (the daemon decides), clearing an
//! address, and what each change came to.

use super::super::{Effect, Workspace};
use super::update::{MAX_VERSION_TYPED, Update};
use super::{CardField, CardLine, MAX_NAME_TYPED, MAX_TYPED, Typing};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{machines, refusals, settings};
use crate::model::forwards::{Asker, ForwardsEffect, port_number};
use crate::model::machines::{MachineId, MachineView};
use yori_client::SshAddress;

impl Workspace {
    /// A card's field clicked: it takes the keyboard, holding
    /// what it shows; another field typed in is put back. Clicking the one
    /// being typed in changes nothing.
    pub fn type_in_card(&mut self, machine: &MachineId, field: CardField) -> Result<(), Said> {
        self.uncopy();
        if self.machine_settings.typing.as_ref().is_some_and(|t| &t.machine == machine && t.field == field) {
            return Ok(());
        }
        let (text, had_ssh) = self.field_holds(machine, field)?;
        self.machine_settings.typing =
            Some(Typing { machine: machine.clone(), field, text, had_ssh, saving: false, elsewhere: None });
        // Its suggestions, `~/.ssh/config`'s hosts, read again.
        if field == CardField::Ssh {
            self.effects.push(Effect::Connect(crate::model::connect::ConnectEffect::Prepare));
        }
        Ok(())
    }

    /// What `machine`'s card's `field` holds when it takes the keyboard,
    /// and the SSH address it had, for the SSH address; or why it can't
    /// be typed in.
    fn field_holds(&self, machine: &MachineId, field: CardField) -> Result<(String, Option<SshAddress>), Said> {
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        let local = machine == self.machines.local_id();
        match field {
            CardField::Version => self.can_update(m).map(|()| (String::new(), None)),
            CardField::Forward => forwards_here(m, local).map(|()| (String::new(), None)),
            CardField::RelayAddress => self.can_edit_home_relay(m).map(|()| (self.home_relay_field_initial(m), None)),
            CardField::SandboxMount | CardField::SandboxClone => Ok((String::new(), None)),
            CardField::DefaultFolder => {
                self.can_edit_default_folder(m).map(|()| (self.default_folder_field_initial(machine), None))
            }
            _ if local => Err(refusals::name_in_config(Theirs::code("name"), Theirs::path("config.toml")).into()),
            CardField::Name => Ok((m.name.clone(), None)),
            CardField::Ssh => Ok((m.ssh.as_ref().map(|s| s.address.clone()).unwrap_or_default(), m.ssh.clone())),
        }
    }

    /// The field typed in gives the keyboard back, putting back what it
    /// held (Escape, or a click elsewhere, so nothing is changed by accident).
    pub fn leave_card_field(&mut self) {
        self.machine_settings.typing = None;
    }

    /// A key while a card has the keyboard: Escape puts the field back
    /// (or cancels the question), Enter applies it, Backspace takes a
    /// character back; `text` is typed.
    pub fn card_key(&mut self, key: Option<&str>, text: &str) {
        if self.machine_settings.typing.is_none() {
            if key == Some("escape") {
                self.cancel_card_question();
            }
            return;
        }
        match key {
            Some("escape") => self.leave_card_field(),
            // A refusal is said on the card.
            Some("enter") => {
                let _ = self.apply_card_field();
            }
            Some("backspace") => {
                if let Some(t) = self.machine_settings.typing.as_mut().filter(|t| !t.saving) {
                    t.text.pop();
                }
            }
            Some("tab") => {}
            _ => self.type_card_text(text),
        }
    }

    /// Text typed (or pasted, or an input method's) into the field: control
    /// characters are left out, and it stops at [`MAX_NAME_TYPED`]
    /// characters for a name, [`MAX_TYPED`] bytes for an SSH address or a
    /// port (the daemon decides what it keeps of a name or an address).
    pub fn type_card_text(&mut self, text: &str) {
        let Some(t) = self.machine_settings.typing.as_mut().filter(|t| !t.saving) else { return };
        let had = t.text.chars().count();
        // Each one taken is pushed, so `n` counts those added so far.
        for (n, ch) in text.chars().filter(|c| !c.is_control()).enumerate() {
            let full = match t.field {
                CardField::Name => had + n >= MAX_NAME_TYPED,
                CardField::Ssh
                | CardField::Forward
                | CardField::RelayAddress
                | CardField::SandboxMount
                | CardField::SandboxClone => t.text.len() + ch.len_utf8() > MAX_TYPED,
                CardField::DefaultFolder => {
                    t.text.len() + ch.len_utf8() > crate::model::files::browse::MAX_DEFAULT_FOLDER
                }
                CardField::Version => had + n >= MAX_VERSION_TYPED,
            };
            if full {
                break;
            }
            t.text.push(ch);
        }
    }

    /// One of `~/.ssh/config`'s hosts picked under the SSH address field:
    /// the field becomes it.
    pub fn suggest_in_card(&mut self, host: &str) -> Result<(), Said> {
        if !self.connect.hosts.iter().any(|h| h == host) {
            return Err(refusals::not_suggested(Theirs::name(host)).into());
        }
        if let Some(t) = self.machine_settings.typing.as_mut().filter(|t| t.field == CardField::Ssh && !t.saving) {
            t.text = host.to_string();
        }
        Ok(())
    }

    /// Enter in a card's field: the name (trimmed: the daemon's rules
    /// decide the rest) sent by the machine's fingerprint, or the SSH
    /// address, checked here as the daemon would. The same as it was
    /// sends nothing.
    pub fn apply_card_field(&mut self) -> Result<(), Said> {
        let Some(t) = self.machine_settings.typing.clone() else { return Ok(()) };
        if t.saving {
            return Ok(());
        }
        self.machines.get(&t.machine).ok_or_else(refusals::no_longer_dialed)?;
        let text = t.text.trim().to_string();
        let applied = self.apply_typed_field(&t, text)?;
        self.machine_settings.typing = match applied {
            Applied::Unchanged => None,
            Applied::Sent => Some(Typing { saving: true, ..t }),
        };
        Ok(())
    }

    fn apply_typed_field(&mut self, t: &Typing, text: String) -> Result<Applied, Said> {
        match t.field {
            CardField::Name => self.apply_name(&t.machine, text),
            CardField::Ssh => self.apply_ssh(t, text),
            CardField::Forward => self.apply_forward(&t.machine, &text),
            CardField::Version => self.apply_version(&t.machine, text),
            CardField::RelayAddress => self.apply_home_relay(&t.machine, text),
            CardField::SandboxMount => {
                self.submit_sandbox_mount(text);
                Ok(Applied::Unchanged)
            }
            CardField::SandboxClone => {
                self.submit_sandbox_clone(text);
                Ok(Applied::Unchanged)
            }
            CardField::DefaultFolder => self.apply_default_folder(&t.machine, &text),
        }
    }

    /// The version typed for `machine`, `machine`'s update to it asked
    /// for at once (nothing typed: the latest): the field gives the
    /// keyboard back either way, the update showing on the card.
    fn apply_version(&mut self, machine: &MachineId, typed: String) -> Result<Applied, Said> {
        let version = Some(typed).filter(|v| !v.is_empty());
        self.machine_settings.typing = None;
        self.update_machine(machine, Update::To(version))?;
        Ok(Applied::Unchanged)
    }

    /// The name typed for `machine`, sent unless it is what it's called.
    fn apply_name(&mut self, machine: &MachineId, name: String) -> Result<Applied, Said> {
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        if name == m.name {
            return Ok(Applied::Unchanged);
        }
        self.effects.push(Effect::NameMachine { machine: machine.clone(), name });
        self.machine_settings.card(machine).name = None;
        Ok(Applied::Sent)
    }

    /// The SSH address typed in `t`, `address`, checked as the daemon
    /// would and sent unless it is what it was: its port kept while the
    /// address is the one it had.
    fn apply_ssh(&mut self, t: &Typing, address: String) -> Result<Applied, Said> {
        let m = self.machines.get(&t.machine).ok_or_else(refusals::no_longer_dialed)?;
        let port = t.had_ssh.as_ref().filter(|h| h.address == address).and_then(|h| h.port);
        let ssh = SshAddress { address, port };
        if m.ssh.as_ref() == Some(&ssh) {
            return Ok(Applied::Unchanged);
        }
        if let Some(why) = ssh.problem().map(Said::AsSent) {
            self.machine_settings.card(&t.machine).ssh = CardLine::refused(why.clone());
            return Err(why);
        }
        self.effects.push(Effect::SetSsh { machine: t.machine.clone(), ssh: Some(ssh) });
        let card = self.machine_settings.card(&t.machine);
        card.ssh = None;
        card.ssh_sending = true;
        Ok(Applied::Sent)
    }

    /// The port typed for `machine` to forward here, sent to this
    /// device's daemon, which answers on the card; a number that isn't a
    /// port is refused there.
    fn apply_forward(&mut self, machine: &MachineId, typed: &str) -> Result<Applied, Said> {
        let port = match port_number(typed) {
            Ok(port) => port,
            Err(why) => {
                self.machine_settings.card(machine).forward = CardLine::refused(why.clone());
                return Err(why);
            }
        };
        let asked = ForwardsEffect::Open { machine: machine.clone(), port, asker: Asker::Card };
        self.effects.push(Effect::Forwards(asked));
        self.machine_settings.card(machine).forward = None;
        Ok(Applied::Sent)
    }

    /// "Clear" beside a card's SSH address: it is taken away.
    pub fn clear_card_ssh(&mut self, machine: &MachineId) -> Result<(), Said> {
        self.uncopy();
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        if m.ssh.is_none() {
            return Err(refusals::no_ssh(Theirs::name(&m.name)).into());
        }
        if self.machine_settings.typing.as_ref().is_some_and(|t| &t.machine == machine && t.field == CardField::Ssh) {
            self.machine_settings.typing = None;
        }
        let card = self.machine_settings.card(machine);
        card.ssh = None;
        card.ssh_sending = true;
        self.effects.push(Effect::SetSsh { machine: machine.clone(), ssh: None });
        Ok(())
    }

    /// `machine.rename <machine> <name>`: the same request a card's name
    /// field sends, by the machine's fingerprint.
    pub(in super::super) fn rename_command(&mut self, args: &[String]) -> Result<(), Said> {
        let usage = || refusals::usage(Theirs::code("machine.rename <machine> <name>")).into();
        let [who, name @ ..] = args else { return Err(usage()) };
        if name.is_empty() {
            return Err(usage());
        }
        let id = self.machines.find(who)?.id.clone();
        if &id == self.machines.local_id() {
            return Err(refusals::name_in_config(Theirs::code("name"), Theirs::path("config.toml")).into());
        }
        self.effects.push(Effect::NameMachine { machine: id, name: name.join(" ").trim().to_string() });
        Ok(())
    }

    /// The daemon answered a rename: done, the field gives the keyboard
    /// back and the card says "Renamed" (the daemon's list, which follows,
    /// says what it is called now: never the text as typed); refused, the
    /// card says why and the person's text stays, to fix. One not
    /// asked from a card is said in the footer.
    pub fn on_named(&mut self, machine: &MachineId, _name: &str, result: Result<(), Said>) {
        let from_field = self
            .machine_settings
            .typing
            .as_ref()
            .is_some_and(|t| &t.machine == machine && t.field == CardField::Name && t.saving);
        if self.machines.get(machine).is_none() {
            if from_field {
                self.machine_settings.typing = None;
            }
            return;
        }
        match result {
            Ok(()) => {
                if from_field {
                    self.machine_settings.typing = None;
                }
                // The name is the daemon's to say: it keeps what it cleans
                // the typed one to (`/` and `:` made `-`, unsafe characters
                // dropped, cut at 64), and its list of machines, which
                // follows, sets it everywhere (or nothing, if that is what
                // it was called already).
                self.machine_settings.card(machine).name = CardLine::done(machines::renamed());
            }
            Err(why) => {
                if from_field && let Some(t) = self.machine_settings.typing.as_mut() {
                    t.saving = false;
                }
                if !from_field && !self.settings_shown() {
                    self.say(why.clone());
                }
                self.machine_settings.card(machine).name = CardLine::refused(why);
            }
        }
    }

    /// The daemon answered an SSH address sent from a card (Enter or
    /// Clear): done, the field gives the keyboard back; refused, the card
    /// says why and the text stays. Whether it was the section's: one sent
    /// from elsewhere (the SSH address card) is never said here.
    pub(in super::super) fn on_card_ssh_set(
        &mut self,
        machine: &MachineId,
        ssh: &Option<SshAddress>,
        result: &Result<(), Said>,
    ) -> bool {
        let Some(card) = self.machine_settings.cards.get_mut(machine).filter(|c| c.ssh_sending) else { return false };
        card.ssh_sending = false;
        let from_field = self
            .machine_settings
            .typing
            .as_ref()
            .is_some_and(|t| &t.machine == machine && t.field == CardField::Ssh && t.saving);
        let card = self.machine_settings.card(machine);
        match result {
            Ok(()) => {
                card.ssh =
                    if ssh.is_some() { CardLine::done(settings::saved()) } else { CardLine::done(machines::cleared()) };
                if from_field {
                    self.machine_settings.typing = None;
                }
            }
            Err(why) => {
                card.ssh = CardLine::refused(why.clone());
                if from_field && let Some(t) = self.machine_settings.typing.as_mut() {
                    t.saving = false;
                }
            }
        }
        true
    }
}

/// Whether `m`'s card takes a port to forward here (`local`: it is this
/// machine), or why not: only another machine's card has forwards, and
/// only one this home owns.
fn forwards_here(m: &MachineView, local: bool) -> Result<(), Said> {
    if local {
        return Err(refusals::no_forward_needed().into());
    }
    if m.is_shared() {
        return Err(refusals::no_forwards(Theirs::name(&m.name)).into());
    }
    Ok(())
}

/// What Enter in a card's field came to.
pub(super) enum Applied {
    /// It holds what the machine has already, or what it asked for was
    /// done at once: nothing waits for an answer, and the field gives the
    /// keyboard back.
    Unchanged,
    /// Sent to the daemon, whose answer comes later.
    Sent,
}
