//! The commands of the machines, and connecting one.

use super::super::super::commands::Command;
use super::super::super::connect::Asked as RunAsked;
use super::super::Workspace;

impl Workspace {
    /// The machines: their star, row, address, name, updates and removal,
    /// and leaving a shared session.
    pub(super) fn machine_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::SetSsh => self.set_ssh_command(args),
            Command::StarMachine => {
                let id = self.machine_arg(args, "machine.star")?;
                self.machines.set_star(&id);
                self.layout_changed = true;
                Ok(())
            }
            Command::CollapseMachine => {
                let id = self.machine_arg(args, "machine.collapse")?;
                if !self.machines.collapsed.remove(&id) {
                    self.machines.collapsed.insert(id);
                }
                self.keep_machines();
                self.layout_changed = true;
                Ok(())
            }
            Command::RemoveMachine => {
                let id = self.machine_arg(args, "machine.remove")?;
                self.ask_to_remove(&id)
            }
            Command::RenameMachine => self.rename_command(args),
            Command::UpdateMachine => self.update_command(args, false),
            Command::UpdateAll => self.update_all(),
            Command::MatchMachine => self.update_command(args, true),
            Command::SettingsMachines => {
                self.open_machine_settings();
                Ok(())
            }
            Command::LeaveShared => match args {
                [machine, session, ..] => {
                    let id = self.machines.find(machine)?.id.clone();
                    self.ask_to_leave(&id, session)
                }
                _ => Err("which session? `session.leave` needs its machine and the session's id".into()),
            },
            Command::GoOn | Command::Linger => {
                let asked = if command == Command::GoOn { RunAsked::GoOn } else { RunAsked::Linger };
                let yes = match args.first().map(String::as_str) {
                    Some("yes") => true,
                    Some("no") => false,
                    _ => return Err(format!("what answer? `{}` needs `yes` or `no`", asked.command())),
                };
                self.answer_run(asked, yes)
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// Connecting a machine: pairing, installing, or adding one by its key.
    pub(super) fn connect_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::ConnectMachine => {
                self.open_connect();
                Ok(())
            }
            Command::OpenPairing => {
                let effects = self.connect.open_window()?;
                self.open_connect();
                self.connect_effects(effects);
                Ok(())
            }
            Command::PairNearby => match args.first() {
                Some(who) => {
                    let effects = self.connect.pair(who)?;
                    self.connect_effects(effects);
                    Ok(())
                }
                None => Err("which machine? `connect.pair` needs its name".into()),
            },
            Command::AnswerPairing => {
                let yes = match args.first().map(String::as_str) {
                    Some("yes") => true,
                    Some("no") => false,
                    _ => return Err("what answer? `connect.answer` needs `yes` or `no`".into()),
                };
                let effects = self.connect.answer(yes)?;
                self.connect_effects(effects);
                Ok(())
            }
            Command::LookNearby => {
                let effects = self.connect.look_again()?;
                self.connect_effects(effects);
                Ok(())
            }
            Command::InstallMachine => {
                let [address, rest @ ..] = args else {
                    return Err("where? `connect.install` needs the SSH address (and a name, if you like)".into());
                };
                self.install(address, rest.first().map(String::as_str))
            }
            Command::AddMachineByKey => {
                let [key, address, rest @ ..] = args else {
                    return Err("which machine? `connect.add-key` needs its key and its address (and a name)".into());
                };
                use super::super::super::connect::FieldId;
                self.connect.page = super::super::super::connect::Page::Advanced;
                self.connect.fields.insert(FieldId::Key, key.clone());
                self.connect.fields.insert(FieldId::KeyAddress, address.clone());
                self.connect.fields.insert(FieldId::KeyName, rest.first().cloned().unwrap_or_default());
                let effects = self.connect.add()?;
                self.connect_effects(effects);
                Ok(())
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }
}
