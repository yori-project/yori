//! Running a command: what each one does, and the shared answers commands need
//! (a machine named, the focused folder, the next pane).

use super::super::commands::{Command, CommandGroup};
use super::super::layout::{PaneId, Rect};
use super::super::machines::MachineId;
use super::{Daemon, Workspace};
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::machines::MachineView;

use std::path::PathBuf;

mod machines;
mod panes;
mod windows;

impl Workspace {
    /// Run `command`, with `args` where it takes one. A command that can't
    /// run says why and changes nothing (product.md: unknown input never
    /// falls back to "the current thing").
    pub fn run(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        self.run_checked(|w| w.command(command, args))
    }

    /// Commands and pane menu actions with a captured target respect the
    /// same prompt and report their result in the same window.
    pub(super) fn run_checked(&mut self, action: impl FnOnce(&mut Self) -> Result<(), Said>) -> Result<(), Said> {
        self.version += 1;
        if self.win().prompt.is_some() {
            return Err(refusals::answer_first().into());
        }
        let result = action(self);
        match &result {
            Ok(()) => self.win_mut().message = None,
            Err(why) => self.win_mut().message = (!self.is_on_the_card(why)).then(|| why.clone()),
        }
        self.win_mut().message_about = result.as_ref().err().and_then(|why| self.refusal_about(why));
        result
    }

    /// The machine `why` is about when it says that machine can't be
    /// reached now ("lab isn't answering"): such a refusal goes from the
    /// footer once that machine's state changes, never left
    /// behind.
    pub(super) fn refusal_about(&self, why: &Said) -> Option<MachineId> {
        let about = |m: &&MachineView| m.reach.refusal(&m.name).as_ref() == Some(why);
        self.machines.list.iter().find(about).map(|m| m.id.clone())
    }

    /// What `command` does (`Workspace::run` says its refusal): its
    /// group's handler runs it.
    fn command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command.group() {
            CommandGroup::Window => self.window_command(command, args),
            CommandGroup::Tab => self.tab_command(command, args),
            CommandGroup::Pane => self.pane_command(command, args),
            CommandGroup::Typing => self.typing_command(command, args),
            CommandGroup::Machine => self.machine_command(command, args),
            CommandGroup::Connect => self.connect_command(command, args),
            CommandGroup::Folder => self.folder_command(command, args),
            CommandGroup::Pin => self.pin_command(command, args),
            CommandGroup::Viewer => self.viewer_command(command, args),
        }
    }

    /// The machine a command's first argument names.
    pub(super) fn machine_arg(&self, args: &[String], command: &str) -> Result<MachineId, Said> {
        match args.first() {
            Some(who) => Ok(self.machines.find(who)?.id.clone()),
            None => Err(refusals::usage(Theirs::code(format!("{command} <machine>"))).into()),
        }
    }

    /// Why nothing can be started on `machine` now, if it can't.
    pub(super) fn refused_on(&self, machine: &MachineId) -> Option<Said> {
        if machine == self.machines.local_id() {
            if self.machines.remote_only {
                return Some(refusals::start_on_paired().into());
            }
            let lost = self.local_connection == Some(yori_client::Connection::Lost);
            return (self.daemon != Daemon::Connected || lost).then(|| refusals::not_connected().into());
        }
        match self.machines.get(machine) {
            Some(m) => m.reach.refusal(&m.name),
            None => Some(self.removed(machine).unwrap_or_else(|| refusals::no_longer_dialed().into())),
        }
    }

    /// The focused pane's folder: the one its program reported, else the
    /// one the daemon lists; else, on this machine, its home folder.
    pub(super) fn focused_folder(&self) -> Option<PathBuf> {
        let pane = self.chosen_pane().and_then(|p| self.panes.get(&p));
        let local = pane.is_none_or(|p| &p.machine == self.machines.local_id());
        let home = if local { self.home.clone() } else { None };
        let Some(pane) = pane else { return home };
        pane.folder.as_ref().map(PathBuf::from).filter(|f| f.is_absolute()).or(home)
    }

    pub(super) fn step_pane(&mut self, step: isize) -> Result<(), Said> {
        let Some(focused) = self.chosen_pane() else { return Err(refusals::no_pane().into()) };
        if self.several_groups() {
            self.step_between_groups(focused, step);
            return Ok(());
        }
        let order = super::super::layout::reading_order(&self.pane_rects_any());
        let Some(i) = order.iter().position(|p| *p == focused) else { return Ok(()) };
        let next = order[(i as isize + step).rem_euclid(order.len() as isize) as usize];
        self.focus(next);
        Ok(())
    }

    /// The rectangles of the tab shown's panes and the `terminal` blocks', the
    /// tab's in a unit area when nothing's measured yet.
    fn pane_rects_any(&self) -> Vec<(PaneId, Rect)> {
        let in_tab = self.layout.active().map(|tab| match self.win().geometry {
            Some(g) => g.pane_rects(&tab.root),
            None => tab.root.rects(Rect::new(0.0, 0.0, 1000.0, 1000.0), 0.0),
        });
        in_tab.into_iter().flatten().chain(self.block_rects()).collect()
    }
}

#[cfg(test)]
mod tests;
