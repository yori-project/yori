//! The editor on another machine's pins: the editor
//! quick action opens a folder on another machine in this machine's
//! editor, over SSH, by that machine's SSH address (`yori connect`
//! recorded it, or `yori machines ssh` set it), with the catalog editor's
//! `remote` form. On a machine with none it opens the **SSH address
//! card**: one field, the `Host` names of `~/.ssh/config` as suggestions
//! (as the Connect screen's), Enter records it (`Client::set_ssh`, which
//! the daemon decides) and then opens what was asked, Escape closes it.
//! Jump anywhere's `machine.set-ssh <machine>` opens the same card to
//! change one.

use super::{Effect, Workspace};
use crate::model::catalog::{self, Entry, NoRemote};
use crate::model::connect::ConnectEffect;
use crate::model::machines::{Kind, MachineId};
use std::path::PathBuf;
use yori_client::SshAddress;

/// What the editor button of a pin on some machine is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorState {
    /// It opens the folder: on this machine, or over SSH by the machine's address.
    Ready,
    /// The machine has no SSH address: clicked, it asks for one (the card).
    NeedsAddress,
    /// The machine's address has a port, which the editor's remote form
    /// can't take: drawn disabled, saying how to do without one.
    CantTakePort,
}

impl EditorState {
    /// What its label adds after "Open <folder> in <editor>" for `machine`
    /// (its tooltip and accessible name).
    pub fn suffix(self, editor: &str, machine: &str) -> String {
        match self {
            EditorState::Ready => String::new(),
            EditorState::NeedsAddress => format!(": needs an SSH address for {machine}"),
            EditorState::CantTakePort => format!(": {}", cant_take_port(editor, machine)),
        }
    }
}

/// Why an editor whose remote form has no `{port}` can't open a folder of
/// a machine whose address has one.
fn cant_take_port(editor: &str, machine: &str) -> String {
    format!("{editor} can't take a port: give {machine} a Host in ~/.ssh/config and use that")
}

/// The most the card's field holds: far past what an address may be
/// ([`yori_client::MAX_SSH_ADDRESS`]), so a paste too long is kept and
/// refused when saved, saying so, never cut to look like an address.
pub const MAX_TYPED: usize = 16 * yori_client::MAX_SSH_ADDRESS;

/// The SSH address card, while it's open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshCard {
    /// The machine it gives an address to.
    pub machine: MachineId,
    /// Its name, as the card says it.
    pub name: String,
    /// What's typed: the address it has, at first.
    pub text: String,
    /// The address it had when the card opened: its port is kept while
    /// what's typed is that address, and dropped with a new one.
    pub had: Option<SshAddress>,
    /// The folders there to open in the editor once it's recorded (the
    /// pin's, or a group's), none when opened from Jump anywhere.
    pub opens: Vec<PathBuf>,
    /// It was sent to the daemon, which hasn't answered yet.
    pub saving: bool,
    /// Why the last Enter was refused, until something is typed.
    pub error: Option<String>,
}

impl Workspace {
    /// The editor a pin on `machine` opens its folder in, and what its button
    /// is: the `editor` setting's, when the catalog lists it as an editor and
    /// it is installed on this machine, where it runs. On another machine, only
    /// an editor with a remote form, for a machine this home is an Owner of:
    /// `None` otherwise, and the button isn't drawn.
    pub fn pin_editor(&self, machine: &MachineId) -> Option<(&Entry, EditorState)> {
        let local = self.machines.local_id();
        let entry = self.editor_entry()?;
        self.installs.of(local).filter(|i| i.has(entry))?;
        if machine == local {
            return Some((entry, EditorState::Ready));
        }
        let m = self.machines.get(machine).filter(|m| m.kind == Kind::Owner)?;
        let form = entry.remote.as_ref()?;
        let state = match &m.ssh {
            None => EditorState::NeedsAddress,
            Some(s) if s.port.is_some() && !form.iter().any(|a| a.contains("{port}")) => EditorState::CantTakePort,
            Some(_) => EditorState::Ready,
        };
        Some((entry, state))
    }

    /// The editor [`Workspace::pin_editor`] gives `machine`, or why it can't
    /// open anything there. One that only needs the machine's address can.
    pub(super) fn usable_editor(&self, machine: &MachineId) -> Result<(&Entry, EditorState), String> {
        if let Some((entry, state)) = self.pin_editor(machine) {
            let name = self.machines.get(machine).map(|m| m.name.as_str()).unwrap_or_default();
            return match state {
                EditorState::CantTakePort => Err(cant_take_port(&entry.name, name)),
                EditorState::Ready | EditorState::NeedsAddress => Ok((entry, state)),
            };
        }
        let here = self.installs.of(self.machines.local_id());
        Err(match (self.editor_entry(), &self.editor, here) {
            (None, Some(id), _) => format!("the editor setting names {id:?}, which isn't an editor in the catalog"),
            (None, None, _) => "the catalog has no editor".to_string(),
            (Some(_), _, None) => "which editors are installed here isn't known yet".to_string(),
            (Some(e), _, Some(here)) if !here.has(e) => format!("{} isn't installed here", e.name),
            (Some(e), _, Some(_)) => format!("{} can't open another machine's folders", e.name),
        })
    }

    /// Open `folders` on `machine` in the editor,
    /// as [`Workspace::pin_editor`] says: the editor's own command on this
    /// machine, through its login shell; for another machine, its remote
    /// form with that machine's SSH address. A machine with none opens the
    /// card, which opens them once one is recorded.
    pub(super) fn open_in_editor(&mut self, machine: &MachineId, folders: Vec<PathBuf>) -> Result<(), String> {
        let local = self.machines.local_id().clone();
        let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
        let (entry, state) = self.usable_editor(machine).map(|(e, s)| (e.clone(), s))?;
        if state == EditorState::NeedsAddress {
            return self.open_ssh_card(machine, folders);
        }
        let installed = self.installs.of(&local).ok_or("which editors are installed isn't known yet")?.clone();
        let ssh = self.machines.get(machine).and_then(|m| m.ssh.clone());
        for folder in folders {
            let folder = folder.display().to_string();
            let argv = match (machine == &local, &ssh) {
                (true, _) => {
                    catalog::start_argv(&entry, &installed, Some(&folder)).ok_or("the editor can't open a folder")?
                }
                (false, Some(ssh)) => catalog::remote_argv(&entry, &installed, ssh, &folder).map_err(|e| match e {
                    NoRemote::NotInstalled => format!("{} isn't installed here", entry.name),
                    NoRemote::NoForm => format!("{} can't open another machine's folders", entry.name),
                    NoRemote::NoPort => cant_take_port(&entry.name, &name),
                    NoRemote::Bad(why) => format!("{} can't open it: {why}", entry.name),
                })?,
                (false, None) => return Err(format!("{name} has no SSH address")),
            };
            self.effects.push(Effect::Open { argv });
            self.editor_opens += 1;
        }
        Ok(())
    }

    /// Open the SSH address card for `machine`: its field holds the
    /// address it has; `opens` are opened in the editor once one is
    /// recorded. The suggestions are read again (`~/.ssh/config`, as the
    /// Connect screen reads them).
    pub(super) fn open_ssh_card(&mut self, machine: &MachineId, opens: Vec<PathBuf>) -> Result<(), String> {
        if machine == self.machines.local_id() {
            return Err("this machine's folders open here, with no SSH address".into());
        }
        let m = self.machines.get(machine).ok_or("that machine isn't known here")?;
        let card = SshCard {
            machine: m.id.clone(),
            name: m.name.clone(),
            text: m.ssh.as_ref().map(|s| s.address.clone()).unwrap_or_default(),
            had: m.ssh.clone(),
            opens,
            saving: false,
            error: None,
        };
        self.win_mut().jump = None;
        self.win_mut().new_tab_menu = None;
        self.win_mut().person_card = None;
        self.win_mut().ssh_card = Some(card);
        self.effects.push(Effect::Connect(ConnectEffect::Prepare));
        Ok(())
    }

    /// `machine.set-ssh <machine>`: the card, to give it an address or change it.
    pub(super) fn set_ssh_command(&mut self, args: &[String]) -> Result<(), String> {
        let [who] = args else { return Err("which machine? machine.set-ssh needs one".into()) };
        let id = self.machines.find(who)?.id.clone();
        self.open_ssh_card(&id, Vec::new())
    }

    /// The suggestions the card shows: `~/.ssh/config`'s `Host` names, as
    /// the Connect screen's.
    pub fn ssh_suggestions(&self) -> &[String] {
        &self.connect.hosts
    }

    /// A key while the card is open: Escape closes it, Enter records what's
    /// typed, Backspace takes a character back; `text` is typed.
    pub fn ssh_card_key(&mut self, key: Option<&str>, text: &str) {
        match key {
            Some("escape") => self.win_mut().ssh_card = None,
            // A refusal is said in the card.
            Some("enter") => {
                let _ = self.ssh_card_save();
            }
            Some("backspace") => {
                if let Some(c) = self.win_mut().ssh_card.as_mut().filter(|c| !c.saving) {
                    c.text.pop();
                    c.error = None;
                }
            }
            _ => self.ssh_card_type(text),
        }
    }

    /// Text typed (or pasted, or an input method's) into the card's field:
    /// control characters are left out, and it stops at [`MAX_TYPED`] bytes
    /// (saving refuses anything past 255).
    pub fn ssh_card_type(&mut self, text: &str) {
        let Some(c) = self.win_mut().ssh_card.as_mut().filter(|c| !c.saving) else { return };
        for ch in text.chars().filter(|c| !c.is_control()) {
            if c.text.len() + ch.len_utf8() > MAX_TYPED {
                break;
            }
            c.text.push(ch);
        }
        if !text.is_empty() {
            c.error = None;
        }
    }

    /// A suggestion picked: the field becomes it.
    pub fn ssh_card_suggest(&mut self, host: &str) -> Result<(), String> {
        if !self.connect.hosts.iter().any(|h| h == host) {
            return Err(format!("{host:?} isn't one of the suggestions"));
        }
        let Some(c) = self.win_mut().ssh_card.as_mut().filter(|c| !c.saving) else { return Ok(()) };
        c.text = host.to_string();
        c.error = None;
        Ok(())
    }

    /// Enter: record what's typed as the machine's SSH address: with the
    /// port it had while it is the address it had, else with none (a port
    /// is the CLI's, `--port`, or a `Host` in the ssh config). One that
    /// can't be one is refused here, saying why, as the daemon would; the
    /// daemon decides.
    pub fn ssh_card_save(&mut self) -> Result<(), String> {
        let Some(c) = self.win_mut().ssh_card.as_mut() else { return Ok(()) };
        if c.saving {
            return Ok(());
        }
        let address = c.text.trim().to_string();
        let port = c.had.as_ref().filter(|h| h.address == address).and_then(|h| h.port);
        let ssh = SshAddress { address, port };
        if let Some(why) = ssh.problem() {
            c.error = Some(why.clone());
            return Err(why);
        }
        c.saving = true;
        c.error = None;
        let machine = c.machine.clone();
        self.effects.push(Effect::SetSsh { machine, ssh: Some(ssh) });
        Ok(())
    }

    /// The daemon answered the card (or `machine.set-ssh`): recorded, the
    /// machine has that address at once (its list comes after) and what the
    /// card was opened for opens; refused, the card says why and stays.
    /// One sent from the settings tab's Machines section is
    /// said on its card there.
    pub fn on_ssh_set(&mut self, machine: &MachineId, ssh: Option<SshAddress>, result: Result<(), String>) {
        let section = self.on_card_ssh_set(machine, &ssh, &result);
        let card = self.win_mut().ssh_card.take_if(|c| &c.machine == machine && c.saving);
        match result {
            Ok(()) => {
                if let Some(m) = self.machines.get_mut(machine) {
                    m.ssh = ssh;
                }
                self.refresh_jump();
                let opens = card.map(|c| c.opens).unwrap_or_default();
                if !opens.is_empty()
                    && let Err(why) = self.open_in_editor(machine, opens)
                {
                    self.say(why);
                }
            }
            // Said in the card, while it's open.
            Err(why) => match card {
                Some(mut c) => {
                    c.saving = false;
                    c.error = Some(why);
                    self.win_mut().ssh_card = Some(c);
                }
                None if !section => self.say(why),
                None => {}
            },
        }
    }
}
