//! Machines: starred, collapsed, removed, renamed, updated, left, their
//! SSH address and their worktrees.

use super::super::super::commands::Command;
use super::super::Workspace;

impl Workspace {
    /// What `command`, a machine's, does.
    pub(super) fn machine_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::OpenWorktrees | Command::CleanUpWorktree => self.worktrees_command(command, args),
            Command::SetSsh => self.set_ssh_command(args),
            Command::StarMachine => self.star_command(args),
            Command::CollapseMachine => self.collapse_command(args),
            Command::RemoveMachine => self.remove_command(args),
            Command::RenameMachine => self.rename_command(args),
            Command::UpdateMachine | Command::MatchMachine => {
                self.update_command(args, command == Command::MatchMachine)
            }
            Command::UpdateAll => self.update_all(),
            Command::LeaveShared => self.leave_command(args),
            _ => unreachable!("only a machine's commands reach `machine_command`"),
        }
    }

    /// `machine.star <machine>`.
    fn star_command(&mut self, args: &[String]) -> Result<(), String> {
        let id = self.machine_arg(args, "machine.star")?;
        self.machines.set_star(&id);
        self.layout_changed = true;
        Ok(())
    }

    /// `machine.collapse <machine>`: collapsed, or expanded again.
    fn collapse_command(&mut self, args: &[String]) -> Result<(), String> {
        let id = self.machine_arg(args, "machine.collapse")?;
        if !self.machines.collapsed.remove(&id) {
            self.machines.collapsed.insert(id);
        }
        self.keep_machines();
        self.layout_changed = true;
        Ok(())
    }

    /// `machine.remove <machine>`: asked first.
    fn remove_command(&mut self, args: &[String]) -> Result<(), String> {
        let id = self.machine_arg(args, "machine.remove")?;
        self.ask_to_remove(&id)
    }

    /// `session.leave <machine> <session>`: asked first.
    fn leave_command(&mut self, args: &[String]) -> Result<(), String> {
        let [machine, session, ..] = args else {
            return Err("which session? `session.leave` needs its machine and the session's id".into());
        };
        let id = self.machines.find(machine)?.id.clone();
        self.ask_to_leave(&id, session)
    }
}
