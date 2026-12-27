//! A changes view's git commands, each a [`GitJob`] for the bridge, and what
//! git said when one is done.

use super::super::Workspace;
use crate::language::messages::{changes, refusals};
use crate::language::{Said, Theirs};
use crate::model::changes::{DiffLayout, GitDone, GitJob, Made, Queued, View, discard_said, listed_said};
use crate::model::commands::Git;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use std::path::{Path, PathBuf};
use yori_client::git::{Compare, Write};

impl Workspace {
    /// What a git command does.
    pub(in super::super) fn git_command(&mut self, g: Git, args: &[String]) -> Result<(), Said> {
        match g {
            Git::OpenChanges => self.open_changes(),
            Git::SwitchBranch => match args.first() {
                Some(branch) => {
                    let (from, machine, folder) = self.focused_repository()?;
                    self.switch_branch(from, &machine, &folder, branch, false)
                }
                None => self.open_switcher(None),
            },
            Git::CreateBranch => match args.first() {
                Some(branch) => {
                    let (from, machine, folder) = self.focused_repository()?;
                    self.switch_branch(from, &machine, &folder, branch, true)
                }
                None => Err(refusals::usage(Theirs::code("git.create-branch <name>")).into()),
            },
            Git::StageHunk
            | Git::UnstageHunk
            | Git::StageFile
            | Git::UnstageFile
            | Git::StageAll
            | Git::UnstageAll
            | Git::DiscardFile
            | Git::DiscardHunk => self.staging_command(g, args),
            Git::Commit => {
                let pane = self.view_pane()?;
                let v = self.changes.get_mut(&pane).expect("found above");
                if let Some(message) = args.first() {
                    v.message = message.clone();
                }
                let message = v.message.trim().to_string();
                if message.is_empty() {
                    return Err(refusals::commit_needs_message().into());
                }
                v.editing = false;
                self.queue_write(pane, Write::Commit(format!("{message}\n")))
            }
            Git::NextFile | Git::PreviousFile => {
                let pane = self.view_pane()?;
                let v = self.changes.get_mut(&pane).expect("found above");
                Ok(v.step_file(if g == Git::NextFile { 1 } else { -1 })?)
            }
            Git::NextHunk | Git::PreviousHunk => {
                let pane = self.view_pane()?;
                let layout = self.diff_layout;
                let v = self.changes.get_mut(&pane).expect("found above");
                v.step_hunk(if g == Git::NextHunk { 1 } else { -1 })?;
                // Its header a little below the top.
                let rows = v.rows(layout);
                if let Some(row) = View::hunk_rows(&rows).get(v.hunk) {
                    v.scroll = row.saturating_sub(2);
                }
                Ok(())
            }
            Git::ToggleLayout => {
                self.diff_layout = match self.diff_layout {
                    DiffLayout::Unified => DiffLayout::SideBySide,
                    DiffLayout::SideBySide => DiffLayout::Unified,
                };
                self.layout_changed = true;
                Ok(())
            }
            Git::ToggleCompare => {
                let pane = self.view_pane()?;
                let v = &self.changes[&pane];
                let next = if v.compare == Compare::Uncommitted { Compare::Branch } else { Compare::Uncommitted };
                self.set_compare(pane, next);
                Ok(())
            }
        }
    }

    pub(super) fn set_compare(&mut self, pane: PaneId, compare: Compare) {
        let Some(v) = self.changes.get_mut(&pane) else { return };
        if v.compare == compare {
            return;
        }
        v.compare = compare;
        v.selected = None;
        v.scroll = 0;
        v.hunk = 0;
        self.read_view(pane);
    }

    pub(in super::super) fn queue_write(&mut self, pane: PaneId, write: impl Into<Queued>) -> Result<(), Said> {
        let machine = self.changes.get(&pane).ok_or_else(refusals::changes_closed)?.machine.clone();
        if let Some(why) = self.removed(&machine) {
            return Err(why);
        }
        let v = self.changes.get_mut(&pane).ok_or_else(refusals::changes_closed)?;
        let job = v.queue(write)?;
        self.push_jobs(Some(pane), &machine, job);
        Ok(())
    }

    /// What a [`GitJob`] for `pane` (a changes view, or none) found.
    pub(in super::super) fn on_changes_git_done(
        &mut self,
        pane: Option<PaneId>,
        machine: &MachineId,
        job: GitJob,
        result: Result<GitDone, Said>,
    ) {
        match job {
            GitJob::Changes { .. } => {
                let Some(pane) = pane else { return };
                self.changes_read(pane, machine, result);
            }
            GitJob::Write { root, write: Write::Switch { .. } } => {
                self.on_switch_done(pane, machine, &root, written(result))
            }
            GitJob::Write { root, .. } => self.on_change_done(pane, machine, &root, written(result)),
            GitJob::List { root, .. } => {
                let said = result.and_then(|d| match d {
                    GitDone::Listed(listed) => Ok(listed_said(listed)),
                    other => Err(other.unexpected()),
                });
                self.on_change_done(pane, machine, &root, said);
            }
            GitJob::Discard { root, discard } => {
                let result = result.and_then(|d| match d {
                    GitDone::Discarded(r) => Ok(r),
                    other => Err(other.unexpected()),
                });
                self.on_change_done(pane, machine, &root, discard_said(&discard, result));
            }
            job @ (GitJob::Blob { .. } | GitJob::Syntax(_) | GitJob::Sizes { .. }) => {
                let Some(v) = pane.and_then(|p| self.changes.get_mut(&p)) else { return };
                v.on_diff_done(job, result);
            }
            GitJob::Branches { folder } => {
                let Some(s) = self.win_mut().switcher.as_mut().filter(|s| &s.machine == machine && s.folder == folder)
                else {
                    return self.picker_heard(pane, result);
                };
                s.on_branches(result.and_then(|d| match d {
                    GitDone::Branches(b) => Ok(b),
                    other => Err(other.unexpected()),
                }));
            }
        }
    }

    fn changes_read(&mut self, pane: PaneId, machine: &MachineId, result: Result<GitDone, Said>) {
        let result = result.and_then(|d| match d {
            GitDone::Changes(r) => Ok(r),
            other => Err(other.unexpected()),
        });
        if let Ok(yori_client::git::ChangesRead::Repository(read)) = &result
            && self.join_checkout(pane, &read.status().root)
        {
            return;
        }
        let active = self.pane_active(pane);
        let Some(v) = self.changes.get_mut(&pane) else { return };
        // Staging keys act on the current selection. Protect it only when this
        // view was already active when the request arrived (not when `--focus`
        // just switched here from a terminal).
        let keep_selection = active && v.selected.is_some() && v.target_file.as_ref().is_some_and(|t| t.defer);
        let next = v.on_read(result);
        if !keep_selection {
            v.reveal_target();
        }
        self.after_read(pane, machine, next);
    }

    /// A switch came back in the repository at `root`: as any change, and
    /// it also closes the switcher, says why it failed in the window, and
    /// every view of the repository is read again.
    fn on_switch_done(&mut self, pane: Option<PaneId>, machine: &MachineId, root: &Path, result: Result<Made, Said>) {
        match pane.and_then(|p| self.changes.get_mut(&p).map(|v| (p, v))) {
            Some((p, v)) => {
                let ok = result.is_ok();
                if let (Err(why), Some(w)) = (&result, self.windows.get_mut(&self.layout.current())) {
                    w.message = Some(why.clone());
                }
                let jobs = v.on_written(result);
                self.push_jobs(Some(p), machine, jobs);
                if ok {
                    self.win_mut().message = None;
                }
            }
            // A switch from a pane's bar.
            None => match result {
                Ok(_) => self.win_mut().message = None,
                Err(why) => self.say(changes::cant_switch(why)),
            },
        }
        self.win_mut().switcher = None;
        // Every view of the repository shows the branch it's on now.
        let views: Vec<PaneId> = self
            .changes
            .iter()
            .filter(|(p, v)| Some(**p) != pane && &v.machine == machine && v.root().map(PathBuf::as_path) == Some(root))
            .map(|(p, _)| *p)
            .collect();
        for p in views {
            self.read_view(p);
        }
        self.git_changed(machine, root);
    }

    /// A change came back in `pane`'s view (none: from a pane's bar), in
    /// the repository at `root`, saying `result`: the view takes its next
    /// change and reads again, and the pane bars of that repository follow.
    fn on_change_done(&mut self, pane: Option<PaneId>, machine: &MachineId, root: &Path, result: Result<Made, Said>) {
        if let Some((p, v)) = pane.and_then(|p| self.changes.get_mut(&p).map(|v| (p, v))) {
            let jobs = v.on_written(result);
            self.push_jobs(Some(p), machine, jobs);
        }
        self.git_changed(machine, root);
    }
}

/// What a write made: what git said of it, if anything.
fn written(result: Result<GitDone, Said>) -> Result<Made, Said> {
    result.map(|d| match d {
        GitDone::Written(said) => Made::from_git(said),
        _ => Made::Whole,
    })
}
