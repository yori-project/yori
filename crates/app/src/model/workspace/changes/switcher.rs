//! The branch switcher: opening it, picking a branch, and switching, told
//! first what comes along.

use super::super::{Asked, Prompt, Workspace};
use super::Switch;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{changes, commands, refusals, words};
use crate::model::changes::GitJob;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::switcher::{Kind, Switcher};
use crate::model::workspace::workers::Worker;
use std::path::Path;
use yori_client::git::Write;

impl Workspace {
    /// Open the branch switcher for the repository of `pane` (a terminal's,
    /// from its bar's branch, or a changes view's), or the focused pane.
    pub fn open_switcher(&mut self, pane: Option<PaneId>) -> Result<(), Said> {
        if let Some(p) = pane {
            self.focus(p);
        }
        let (from, machine, folder) = self.focused_repository()?;
        if let Some(why) = self.refused_on(&machine) {
            return Err(why);
        }
        if !self.changes.contains_key(&from) && self.git.status(&machine, &folder).is_none() {
            return Err(refusals::not_in_repository().into());
        }
        self.win_mut().person_card = None;
        self.win_mut().switcher = Some(Switcher::new(machine.clone(), folder.clone(), from));
        self.push_jobs(None, &machine, [GitJob::Branches { folder }]);
        Ok(())
    }

    /// Switch to what the switcher has picked (Enter, or a click on its row).
    pub fn switcher_pick(&mut self, row: Option<usize>) -> Result<(), Said> {
        let Some(s) = self.win_mut().switcher.as_mut() else { return Ok(()) };
        if let Some(r) = row {
            s.selected = r;
        }
        let Some(item) = s.picked() else { return Err(refusals::no_branch_matches().into()) };
        let (from, machine, folder) = (s.pane, s.machine.clone(), s.folder.clone());
        if item.kind == Kind::Current {
            self.win_mut().switcher = None;
            return Ok(());
        }
        let result = self.switch_branch(from, &machine, &folder, &item.name, item.kind == Kind::Create);
        if result.is_ok() {
            self.win_mut().switcher = None;
        }
        result
    }

    /// Switch the repository `folder` is in to `branch` (made first with
    /// `create`), asked from pane `from`: told first what comes along.
    pub fn switch_branch(
        &mut self,
        from: PaneId,
        machine: &MachineId,
        folder: &Path,
        branch: &str,
        create: bool,
    ) -> Result<(), Said> {
        if let Some(why) = yori_client::git::changes::bad_branch_name(branch) {
            return Err(Said::AsSent(why));
        }
        let view = self.changes.get(&from);
        let status = match view {
            Some(v) => v.read.as_ref().map(|r| r.status()),
            None => self.git.status(machine, folder),
        };
        let Some(status) = status else { return Err(refusals::repository_unread().into()) };
        if status.branch.as_deref() == Some(branch) && !create {
            return Err(refusals::on_branch_already(Theirs::name(branch)).into());
        }
        let root = status.root.clone();
        let switch = Switch {
            machine: machine.clone(),
            root: root.clone(),
            branch: branch.to_string(),
            create,
            view: view.map(|_| from),
        };
        let comes_along = comes_along(status.files.len() as u64, status.cut);
        let works_here = self.works_in(machine, &root, from);
        let told: Vec<Said> = comes_along.into_iter().chain(works_here).collect();
        if told.is_empty() {
            self.run_switch(switch);
            return Ok(());
        }
        let name = Theirs::name(branch);
        let question = if create { changes::create_question(name) } else { changes::switch_question(name) };
        self.win_mut().prompt = Some(Prompt {
            dimmed: None,
            text: told.into_iter().fold(question.into(), |said, next| words::sentences(said, next).into()),
            confirm: commands::switch_branch().into(),
            action: Asked::Switch(switch),
            pane: self.panes.contains_key(&from).then_some(from),
        });
        Ok(())
    }

    /// Who else works in the checkout at `root` of `machine`: its running
    /// terminals but the one pane `from` shows.
    fn works_in(&self, machine: &MachineId, root: &Path, from: PaneId) -> Option<Said> {
        let own = self.panes.get(&from).and_then(|p| p.terminal.clone());
        let others: Vec<Worker> = self
            .sessions_of(machine)
            .iter()
            .flat_map(|s| s.terminals.iter().map(move |t| (s, t)))
            .filter(|(_, t)| Some(&t.id) != own.as_ref() && t.state == yori_client::TerminalState::Running)
            .filter(|(_, t)| t.folder.as_ref().is_some_and(|f| f.starts_with(root)))
            .map(|(s, t)| self.worker_in(machine, s, t))
            .collect();
        Worker::all_here(&others)
    }

    /// Run a switch (answered yes, or nothing to say first).
    pub(in super::super) fn run_switch(&mut self, s: Switch) {
        let write = Write::Switch { branch: s.branch, create: s.create };
        if let Some(pane) = s.view
            && self.changes.contains_key(&pane)
        {
            if let Err(why) = self.queue_write(pane, write) {
                self.say(why);
            }
            return;
        }
        self.push_jobs(None, &s.machine.clone(), [GitJob::Write { root: s.root, write }]);
    }
}

/// What a switch takes along: the `files` not committed, at least so many
/// where the read was `cut`.
fn comes_along(files: u64, cut: bool) -> Option<Said> {
    match (files, cut) {
        (0, _) => None,
        (_, true) => Some(changes::at_least_files_come(files).into()),
        (_, false) => Some(changes::files_come(files).into()),
    }
}
