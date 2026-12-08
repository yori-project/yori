//! A changes view's git commands, each a [`GitJob`] for the bridge, and what
//! git said when one is done.

use super::super::Workspace;
use crate::model::changes::{DiffLayout, GitDone, GitJob, List, View};
use crate::model::commands::Git;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use yori_client::git::{Compare, Write};

impl Workspace {
    /// What a git command does.
    pub(in super::super) fn git_command(&mut self, g: Git, args: &[String]) -> Result<(), String> {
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
                None => Err("which branch? `git.create-branch` needs its name".into()),
            },
            Git::StageHunk | Git::UnstageHunk => {
                let pane = self.view_pane()?;
                let list = if g == Git::StageHunk { List::Unstaged } else { List::Staged };
                let (path, index) = match args {
                    [path, n, ..] => {
                        let n: usize = n.parse().ok().filter(|n| *n >= 1).ok_or("a hunk is numbered from 1")?;
                        (path.clone(), n - 1)
                    }
                    [_] => return Err("which hunk? give the file and its number from 1".into()),
                    [] => {
                        let v = &self.changes[&pane];
                        let (shown, file) = v.file().ok_or("there's no file shown")?;
                        if shown != list {
                            return Err(if list == List::Unstaged {
                                "that file's changes are staged already".into()
                            } else {
                                "that file's changes aren't staged".into()
                            });
                        }
                        (file.path.clone(), v.hunk)
                    }
                };
                let write = self.changes[&pane].hunk_write(list, &path, index)?;
                self.queue_write(pane, write)
            }
            Git::StageFile | Git::UnstageFile => {
                let pane = self.view_pane()?;
                let list = if g == Git::StageFile { List::Unstaged } else { List::Staged };
                let path = match args.first() {
                    Some(p) => p.clone(),
                    None => self.changes[&pane].file().map(|(_, f)| f.path.clone()).ok_or("there's no file shown")?,
                };
                let write = self.changes[&pane].file_write(list, &path)?;
                self.queue_write(pane, write)
            }
            Git::Commit => {
                let pane = self.view_pane()?;
                let v = self.changes.get_mut(&pane).expect("found above");
                if let Some(message) = args.first() {
                    v.message = message.clone();
                }
                let message = v.message.trim().to_string();
                if message.is_empty() {
                    return Err("a commit needs a message".into());
                }
                v.editing = false;
                self.queue_write(pane, Write::Commit(format!("{message}\n")))
            }
            Git::NextFile | Git::PreviousFile => {
                let pane = self.view_pane()?;
                let v = self.changes.get_mut(&pane).expect("found above");
                v.step_file(if g == Git::NextFile { 1 } else { -1 })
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

    pub(in super::super) fn queue_write(&mut self, pane: PaneId, write: Write) -> Result<(), String> {
        let machine = self.changes.get(&pane).ok_or("that changes view has closed")?.machine.clone();
        if let Some(why) = self.removed(&machine) {
            return Err(why);
        }
        let v = self.changes.get_mut(&pane).ok_or("that changes view has closed")?;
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
        result: Result<GitDone, String>,
    ) {
        match job {
            GitJob::Changes { .. } => {
                let Some(pane) = pane else { return };
                let Some(v) = self.changes.get_mut(&pane) else { return };
                let result = result.and_then(|d| match d {
                    GitDone::Changes(r) => Ok(r),
                    other => Err(format!("git said {other:?}")),
                });
                let next = v.on_read(result);
                self.after_read(pane, machine, next);
            }
            GitJob::Write { root, write } => {
                let result = result.map(|d| match d {
                    GitDone::Written(id) => id,
                    _ => String::new(),
                });
                let switched = matches!(write, Write::Switch { .. });
                match pane.and_then(|p| self.changes.get_mut(&p).map(|v| (p, v))) {
                    Some((p, v)) => {
                        let ok = result.is_ok();
                        if let (Err(why), true) = (&result, switched)
                            && let Some(w) = self.windows.get_mut(&self.layout.current())
                        {
                            w.message = Some(why.clone());
                        }
                        let jobs = v.on_written(result);
                        self.push_jobs(Some(p), machine, jobs);
                        if ok && switched {
                            self.win_mut().message = None;
                        }
                    }
                    // A switch from a pane's bar.
                    None => match result {
                        Ok(_) => self.win_mut().message = None,
                        Err(why) => self.say(format!("couldn't switch branch: {why}")),
                    },
                }
                if switched {
                    self.win_mut().switcher = None;
                    // Every view of the repository shows the branch it's on now.
                    let views: Vec<PaneId> = self
                        .changes
                        .iter()
                        .filter(|(p, v)| Some(**p) != pane && &v.machine == machine && v.root() == Some(&root))
                        .map(|(p, _)| *p)
                        .collect();
                    for p in views {
                        self.read_view(p);
                    }
                }
                // The pane bars of that repository follow.
                self.git_changed(machine, &root);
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
                    other => Err(format!("git said {other:?}")),
                }));
            }
        }
    }
}
