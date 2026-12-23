//! The branch switcher: opening it, picking a branch, and switching, told
//! first what comes along.

use super::super::{Asked, Prompt, Workspace};
use super::Switch;
use crate::language::Said;
use crate::model::changes::GitJob;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::switcher::{Kind, Switcher};
use std::path::Path;
use yori_client::git::{FileKind, Write};

/// `text` with its first letter a capital, as a sentence starts.
pub(super) fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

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
            return Err("this folder isn't in a repository".into());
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
        let Some(item) = s.picked() else { return Err("no branch matches".into()) };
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
            return Err(why.into());
        }
        let view = self.changes.get(&from);
        let status = match view {
            Some(v) => v.read.as_ref().map(|r| r.status()),
            None => self.git.status(machine, folder),
        };
        let Some(status) = status else { return Err("the repository hasn't been read yet: try again".into()) };
        if status.branch.as_deref() == Some(branch) && !create {
            return Err(format!("{branch} is checked out already").into());
        }
        let root = status.root.clone();
        let changed = status.files.iter().filter(|f| f.kind != FileKind::New).count();
        let new = status.files.iter().filter(|f| f.kind == FileKind::New).count();
        let switch = Switch {
            machine: machine.clone(),
            root: root.clone(),
            branch: branch.to_string(),
            create,
            view: view.map(|_| from),
        };
        let mut said = Vec::new();
        let files = |n: usize, what: &str| format!("{n} {what} file{}", if n == 1 { "" } else { "s" });
        let listed = match (changed, new) {
            (0, 0) => None,
            (c, 0) => Some(files(c, "changed")),
            (0, n) => Some(files(n, "new")),
            (c, n) => Some(format!("{} and {}", files(c, "changed"), files(n, "new"))),
        };
        if let Some(listed) = listed {
            // A cut read listed only some of them.
            let at_least = if status.cut { "At least " } else { "" };
            let verb = if changed + new == 1 && !status.cut { "comes" } else { "come" };
            said.push(format!("{at_least}{listed} {verb} with you to {branch}."));
        }
        // Other terminals working in this checkout.
        let own = self.panes.get(&from).and_then(|p| p.terminal.clone());
        let others: Vec<String> = self
            .sessions_of(machine)
            .iter()
            .flat_map(|s| s.terminals.iter().map(move |t| (s, t)))
            .filter(|(_, t)| Some(&t.id) != own.as_ref() && t.state == yori_client::TerminalState::Running)
            .filter(|(_, t)| t.folder.as_ref().is_some_and(|f| f.starts_with(&root)))
            .map(|(s, t)| self.worker_in(machine, s, t))
            .collect();
        if let Some(sentence) = Self::work_here(&others) {
            said.push(if said.is_empty() { capitalised(&sentence) } else { format!("Mind: {sentence}") });
        }
        if said.is_empty() {
            self.run_switch(switch);
            return Ok(());
        }
        let verb = if create { format!("Create {branch} and switch to it?") } else { format!("Switch to {branch}?") };
        self.win_mut().prompt = Some(Prompt {
            dimmed: None,
            text: format!("{verb} {}", said.join(" ")).into(),
            confirm: "Switch branch".into(),
            action: Asked::Switch(switch),
            pane: self.panes.contains_key(&from).then_some(from),
        });
        Ok(())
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
