//! A card's fields: typing into the name and SSH address, applying
//! what was typed (the daemon decides), clearing an address, and what each
//! change came to.

use super::super::{Effect, Workspace};
use super::update::{MAX_VERSION_TYPED, Update};
use super::{CardField, MAX_NAME_TYPED, MAX_TYPED, Said, Typing};
use crate::model::machines::MachineId;
use yori_client::SshAddress;

impl Workspace {
    /// A card's field clicked: it takes the keyboard, holding
    /// what it shows; another field typed in is put back. Clicking the one
    /// being typed in changes nothing.
    pub fn type_in_card(&mut self, machine: &MachineId, field: CardField) -> Result<(), String> {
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
    fn field_holds(&self, machine: &MachineId, field: CardField) -> Result<(String, Option<SshAddress>), String> {
        let m = self.machines.get(machine).ok_or("that machine is no longer dialed")?;
        if field == CardField::Version {
            self.can_update(m)?;
        } else if machine == self.machines.local_id() {
            return Err("set `name` in config.toml to change this machine's name".into());
        }
        Ok(match field {
            CardField::Name => (m.name.clone(), None),
            CardField::Ssh => (m.ssh.as_ref().map(|s| s.address.clone()).unwrap_or_default(), m.ssh.clone()),
            CardField::Version => (String::new(), None),
        })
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
    /// characters for a name, [`MAX_TYPED`] bytes for an SSH address (the
    /// daemon decides what it keeps of either).
    pub fn type_card_text(&mut self, text: &str) {
        let Some(t) = self.machine_settings.typing.as_mut().filter(|t| !t.saving) else { return };
        let had = t.text.chars().count();
        // Each one taken is pushed, so `n` counts those added so far.
        for (n, ch) in text.chars().filter(|c| !c.is_control()).enumerate() {
            let full = match t.field {
                CardField::Name => had + n >= MAX_NAME_TYPED,
                CardField::Ssh => t.text.len() + ch.len_utf8() > MAX_TYPED,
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
    pub fn suggest_in_card(&mut self, host: &str) -> Result<(), String> {
        if !self.connect.hosts.iter().any(|h| h == host) {
            return Err(format!("{host:?} isn't one of the suggestions"));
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
    pub fn apply_card_field(&mut self) -> Result<(), String> {
        let Some(t) = self.machine_settings.typing.clone() else { return Ok(()) };
        if t.saving {
            return Ok(());
        }
        self.machines.get(&t.machine).ok_or("that machine is no longer dialed")?;
        let text = t.text.trim().to_string();
        let applied = match t.field {
            CardField::Name => self.apply_name(&t.machine, text)?,
            CardField::Ssh => self.apply_ssh(&t, text)?,
            CardField::Version => {
                let version = Some(text).filter(|v| !v.is_empty());
                self.machine_settings.typing = None;
                return self.update_machine(&t.machine, Update::To(version));
            }
        };
        match applied {
            Applied::Unchanged => self.machine_settings.typing = None,
            Applied::Sent => {
                if let Some(t) = self.machine_settings.typing.as_mut() {
                    t.saving = true;
                }
            }
        }
        Ok(())
    }

    /// The name typed for `machine`, sent unless it is what it's called.
    fn apply_name(&mut self, machine: &MachineId, name: String) -> Result<Applied, String> {
        let m = self.machines.get(machine).ok_or("that machine is no longer dialed")?;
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
    fn apply_ssh(&mut self, t: &Typing, address: String) -> Result<Applied, String> {
        let m = self.machines.get(&t.machine).ok_or("that machine is no longer dialed")?;
        let port = t.had_ssh.as_ref().filter(|h| h.address == address).and_then(|h| h.port);
        let ssh = SshAddress { address, port };
        if m.ssh.as_ref() == Some(&ssh) {
            return Ok(Applied::Unchanged);
        }
        if let Some(why) = ssh.problem() {
            self.machine_settings.card(&t.machine).ssh = Said::refused(why.clone());
            return Err(why);
        }
        self.effects.push(Effect::SetSsh { machine: t.machine.clone(), ssh: Some(ssh) });
        let card = self.machine_settings.card(&t.machine);
        card.ssh = None;
        card.ssh_sending = true;
        Ok(Applied::Sent)
    }

    /// "Clear" beside a card's SSH address: it is taken away.
    pub fn clear_card_ssh(&mut self, machine: &MachineId) -> Result<(), String> {
        self.uncopy();
        let m = self.machines.get(machine).ok_or("that machine is no longer dialed")?;
        if m.ssh.is_none() {
            return Err(format!("{} has no SSH address", m.name));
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
    pub(in super::super) fn rename_command(&mut self, args: &[String]) -> Result<(), String> {
        let [who, name @ ..] = args else { return Err("which machine? `machine.rename` needs it and a name".into()) };
        if name.is_empty() {
            return Err("what name? `machine.rename` needs the machine and its new name".into());
        }
        let id = self.machines.find(who)?.id.clone();
        if &id == self.machines.local_id() {
            return Err("set `name` in config.toml to change this machine's name".into());
        }
        self.effects.push(Effect::NameMachine { machine: id, name: name.join(" ").trim().to_string() });
        Ok(())
    }

    /// The daemon answered a rename: done, the field gives the keyboard
    /// back and the card says "Renamed" (the daemon's list, which follows,
    /// says what it is called now: never the text as typed); refused, the
    /// card says why and the person's text stays, to fix. One not
    /// asked from a card is said in the footer.
    pub fn on_named(&mut self, machine: &MachineId, _name: &str, result: Result<(), String>) {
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
                self.machine_settings.card(machine).name = Said::done("Renamed");
            }
            Err(why) => {
                if from_field && let Some(t) = self.machine_settings.typing.as_mut() {
                    t.saving = false;
                }
                if !from_field && !self.settings_shown() {
                    self.say(why.clone());
                }
                self.machine_settings.card(machine).name = Said::refused(why);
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
        result: &Result<(), String>,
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
                card.ssh = if ssh.is_some() { Said::done("Saved") } else { Said::done("Cleared") };
                if from_field {
                    self.machine_settings.typing = None;
                }
            }
            Err(why) => {
                card.ssh = Said::refused(why.clone());
                if from_field && let Some(t) = self.machine_settings.typing.as_mut() {
                    t.saving = false;
                }
            }
        }
        true
    }
}

/// What Enter in a card's field came to.
enum Applied {
    /// It holds what the machine has already: nothing is sent, and the
    /// field gives the keyboard back.
    Unchanged,
    /// Sent to the daemon, whose answer comes later.
    Sent,
}
