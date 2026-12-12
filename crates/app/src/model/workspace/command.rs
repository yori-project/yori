//! Running a command: what each one does, and the shared answers commands need
//! (a machine named, the focused folder, the next pane).

use super::super::commands::{Command, Family};
use super::super::layout::{PaneId, Rect};
use super::super::machines::MachineId;
use super::{Daemon, Workspace};

mod app_commands;
mod connect_commands;
mod key_commands;
mod machine_commands;
mod pane_commands;
mod people_commands;
mod tab_commands;
mod window_commands;
use std::path::PathBuf;

impl Workspace {
    /// Run `command`, with `args` where it takes one. A command that can't
    /// run says why and changes nothing (product.md: unknown input never
    /// falls back to "the current thing").
    pub fn run(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        self.version += 1;
        if self.win().prompt.is_some() {
            return Err("answer the question first".into());
        }
        let result = self.command(command, args);
        match &result {
            Ok(()) => self.win_mut().message = None,
            Err(why) => self.win_mut().message = Some(why.clone()),
        }
        self.win_mut().message_about = result.as_ref().err().and_then(|why| self.refusal_about(why));
        result
    }

    /// The machine `why` is about when it says that machine can't be
    /// reached now ("lab isn't answering"): such a refusal goes from the
    /// footer once that machine's state changes, never left
    /// behind.
    pub(super) fn refusal_about(&self, why: &str) -> Option<MachineId> {
        self.machines.list.iter().find(|m| m.reach.refusal(&m.name).as_deref() == Some(why)).map(|m| m.id.clone())
    }

    /// What `command` does (`Workspace::run` says its refusal): its
    /// family's handler runs it.
    fn command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command.family() {
            Family::App => self.app_command(command, args),
            Family::Windows => self.window_command(command, args),
            Family::Tabs => self.tab_command(command, args),
            Family::Panes => self.pane_command(command, args),
            Family::People => self.people_command(command, args),
            Family::Machines => self.machine_command(command, args),
            Family::Connect => self.connect_command(command, args),
            Family::Files => self.files_command(command, args),
            Family::Git => self.git_family_command(command, args),
            Family::Keys => self.key_command(command, args),
        }
    }

    /// The changes view's and the branch switcher's commands, and the git
    /// menu's.
    fn git_family_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::Git(g) => self.git_command(g, args),
            Command::GitMenu(g) => self.git_menu_command(g, args),
            _ => unreachable!("only git's commands reach `git_family_command`"),
        }
    }

    /// The machine a command's first argument names.
    pub(super) fn machine_arg(&self, args: &[String], command: &str) -> Result<MachineId, String> {
        match args.first() {
            Some(who) => Ok(self.machines.find(who)?.id.clone()),
            None => Err(format!("which machine? `{command}` needs its name")),
        }
    }

    /// Why nothing can be started on `machine` now, if it can't.
    pub(super) fn refused_on(&self, machine: &MachineId) -> Option<String> {
        if machine == self.machines.local_id() {
            return (self.daemon != Daemon::Connected).then(|| "not connected to the daemon".to_string());
        }
        match self.machines.get(machine) {
            Some(m) => m.reach.refusal(&m.name),
            None => Some(self.removed(machine).unwrap_or_else(|| "that machine is no longer dialed".into())),
        }
    }

    /// The focused pane's folder: the one its program reported, else the
    /// one the daemon lists; else, on this machine, its home folder.
    pub(super) fn focused_folder(&self) -> Option<PathBuf> {
        let pane = self.layout.focused().and_then(|p| self.panes.get(&p));
        let local = pane.is_none_or(|p| &p.machine == self.machines.local_id());
        let home = if local { self.home.clone() } else { None };
        let Some(pane) = pane else { return home };
        pane.folder.as_ref().map(PathBuf::from).filter(|f| f.is_absolute()).or(home)
    }

    fn step_pane(&mut self, step: isize) -> Result<(), String> {
        let Some(focused) = self.layout.focused() else { return Err("there's no pane to move from".into()) };
        let order = super::super::layout::reading_order(&self.pane_rects_any());
        let Some(i) = order.iter().position(|p| *p == focused) else { return Ok(()) };
        let next = order[(i as isize + step).rem_euclid(order.len() as isize) as usize];
        self.layout.focus(next);
        self.layout_changed = true;
        Ok(())
    }

    /// The tab shown's pane rectangles, in a unit area when nothing's measured yet.
    fn pane_rects_any(&self) -> Vec<(PaneId, Rect)> {
        let Some(tab) = self.layout.active() else { return Vec::new() };
        match self.win().geometry {
            Some(g) => tab.root.rects(g.pane_area, g.gap),
            None => tab.root.rects(Rect::new(0.0, 0.0, 1000.0, 1000.0), 0.0),
        }
    }
}

#[cfg(test)]
mod tests;
