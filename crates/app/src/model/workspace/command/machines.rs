//! The commands of the machines, and connecting one.

use super::super::super::commands::Command;
use super::super::super::connect::Asked as RunAsked;
use super::super::Workspace;
use crate::language::Said;

impl Workspace {
    /// The machines: their star, row, address, name, updates, forwards and
    /// removal, and leaving a shared session.
    pub(super) fn machine_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::StarMachine
            | Command::CollapseMachine
            | Command::RemoveMachine
            | Command::RenameMachine
            | Command::SetSsh
            | Command::SettingsMachines => self.machine_row_command(command, args),
            Command::UpdateMachine | Command::UpdateAll | Command::MatchMachine => {
                self.machine_update_command(command, args)
            }
            Command::LeaveShared => self.leave_shared_command(args),
            Command::GoOn | Command::Linger => self.install_answer_command(command, args),
            Command::ForwardOpen | Command::ForwardStop => self.forward_command(command, args),
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// A machine's sidebar row, SSH address, name, removal or settings card.
    fn machine_row_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::SetSsh => self.set_ssh_command(args),
            Command::StarMachine => self.star_machine_command(args),
            Command::CollapseMachine => self.collapse_machine_command(args),
            Command::RemoveMachine => {
                let id = self.machine_arg(args, "machine.remove")?;
                self.ask_to_remove(&id)
            }
            Command::RenameMachine => self.rename_command(args),
            Command::SettingsMachines => {
                self.open_machine_settings();
                Ok(())
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// `machine.star <machine>`.
    fn star_machine_command(&mut self, args: &[String]) -> Result<(), Said> {
        let id = self.machine_arg(args, "machine.star")?;
        self.machines.set_star(&id);
        self.layout_changed = true;
        Ok(())
    }

    /// `machine.collapse <machine>`: collapsed, or expanded again.
    fn collapse_machine_command(&mut self, args: &[String]) -> Result<(), Said> {
        let id = self.machine_arg(args, "machine.collapse")?;
        if !self.machines.collapsed.remove(&id) {
            self.machines.collapsed.insert(id);
        }
        self.keep_machines();
        self.layout_changed = true;
        Ok(())
    }

    /// Updating one machine, every machine, or matching this one.
    fn machine_update_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::UpdateMachine => self.update_command(args, false),
            Command::UpdateAll => self.update_all(),
            Command::MatchMachine => self.update_command(args, true),
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// `session.leave <machine> <session>`.
    fn leave_shared_command(&mut self, args: &[String]) -> Result<(), Said> {
        let [machine, session, ..] = args else {
            return Err("which session? `session.leave` needs its machine and the session's id".into());
        };
        let id = self.machines.find(machine)?.id.clone();
        self.ask_to_leave(&id, session)
    }

    /// Answering an SSH install's go-ahead or linger prompt (`yes` or `no`).
    fn install_answer_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        let asked = if command == Command::GoOn { RunAsked::GoOn } else { RunAsked::Linger };
        let yes = parse_yes_no(args, asked.command())?;
        self.answer_run(asked, yes)
    }

    /// Connecting a machine: pairing, installing, or adding one by its key.
    pub(super) fn connect_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::ConnectMachine => {
                self.open_connect();
                Ok(())
            }
            Command::OpenPairing => self.open_pairing_command(),
            Command::PairNearby => self.pair_nearby_command(args),
            Command::AnswerPairing => {
                let yes = parse_yes_no(args, "connect.answer")?;
                let effects = self.connect.answer(yes)?;
                self.connect_effects(effects);
                Ok(())
            }
            Command::LookNearby => {
                let effects = self.connect.look_again()?;
                self.connect_effects(effects);
                Ok(())
            }
            Command::InstallMachine => self.install_machine_command(args),
            Command::AddMachineByKey => self.add_machine_by_key_command(args),
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// `connect.open-pairing`: refuse cleanly in remote-only mode.
    fn open_pairing_command(&mut self) -> Result<(), Said> {
        if self.machines.remote_only {
            return Err("this device runs in remote-only mode: pair from here to your Linux server".into());
        }
        let effects = self.connect.open_window()?;
        self.open_connect();
        self.connect_effects(effects);
        Ok(())
    }

    /// `connect.pair <machine>`.
    fn pair_nearby_command(&mut self, args: &[String]) -> Result<(), Said> {
        let Some(who) = args.first() else {
            return Err("which machine? `connect.pair` needs its name".into());
        };
        let effects = self.connect.pair(who)?;
        self.connect_effects(effects);
        Ok(())
    }

    /// `connect.install <address> [name]`.
    fn install_machine_command(&mut self, args: &[String]) -> Result<(), Said> {
        let [address, rest @ ..] = args else {
            return Err("where? `connect.install` needs the SSH address (and a name, if you like)".into());
        };
        self.install(address, rest.first().map(String::as_str))
    }

    /// `connect.add-key <key> <address> [name]`.
    fn add_machine_by_key_command(&mut self, args: &[String]) -> Result<(), Said> {
        let [key, address, rest @ ..] = args else {
            return Err("which machine? `connect.add-key` needs its key and its address (and a name)".into());
        };
        use super::super::super::connect::{FieldId, Page};
        self.connect.page = Page::Advanced;
        self.connect.fields.insert(FieldId::Key, key.clone());
        self.connect.fields.insert(FieldId::KeyAddress, address.clone());
        self.connect.fields.insert(FieldId::KeyName, rest.first().cloned().unwrap_or_default());
        let effects = self.connect.add()?;
        self.connect_effects(effects);
        Ok(())
    }
}

/// Parse `yes` or `no` as the first argument of `command`.
fn parse_yes_no(args: &[String], command: &str) -> Result<bool, Said> {
    match args.first().map(String::as_str) {
        Some("yes") => Ok(true),
        Some("no") => Ok(false),
        _ => Err(format!("what answer? `{command}` needs `yes` or `no`").into()),
    }
}
