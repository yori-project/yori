//! Staging and unstaging from a command (a file, a hunk, every file a list
//! shows) and discarding, on the changes view the commands act on, and
//! naming the hunk a command means.

use super::super::Workspace;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::changes::List;
use crate::model::commands::{Command, Git};
use crate::model::layout::PaneId;

impl Workspace {
    /// The commands that stage, unstage or discard.
    pub(super) fn staging_command(&mut self, g: Git, args: &[String]) -> Result<(), Said> {
        match g {
            Git::StageHunk | Git::UnstageHunk => self.stage_hunk_command(g, args),
            Git::StageFile | Git::UnstageFile => self.stage_file_command(g, args),
            Git::StageAll => self.stage_all(self.view_pane()?, List::Unstaged),
            Git::UnstageAll => self.stage_all(self.view_pane()?, List::Staged),
            Git::DiscardFile => self.discard_file_command(args),
            _ => self.discard_hunk_command(args),
        }
    }

    /// Stage all (`list` Not staged) or Unstage all (Staged) in `pane`'s
    /// view: one change, queued behind any running.
    pub(super) fn stage_all(&mut self, pane: PaneId, list: List) -> Result<(), Said> {
        let write = self.changes.get(&pane).ok_or_else(refusals::changes_closed)?.all_write(list)?;
        self.queue_write(pane, write)
    }

    /// `changes.stage-hunk [path n]`, `changes.unstage-hunk [path n]`.
    pub(super) fn stage_hunk_command(&mut self, g: Git, args: &[String]) -> Result<(), Said> {
        let pane = self.view_pane()?;
        let list = hunk_list(g);
        let (path, index) = self.named_hunk(pane, g, args)?;
        let write = self.changes[&pane].hunk_write(list, &path, index)?;
        self.queue_write(pane, write)
    }

    /// `changes.stage-file [path]`, `changes.unstage-file [path]`.
    pub(super) fn stage_file_command(&mut self, g: Git, args: &[String]) -> Result<(), Said> {
        let pane = self.view_pane()?;
        let list = if g == Git::StageFile { List::Unstaged } else { List::Staged };
        let path = match args.first() {
            Some(p) => p.clone(),
            None => self.changes[&pane].file().map(|(_, f)| f.path.clone()).ok_or_else(refusals::no_file_shown)?,
        };
        let write = self.changes[&pane].file_write(list, &path)?;
        self.queue_write(pane, write)
    }

    /// The hunk a command's `[path n]` names (`n` from 1), else the keyed
    /// hunk of the file shown, which must be in the list `g` acts on: its
    /// path and place (from 0).
    pub(super) fn named_hunk(&self, pane: PaneId, g: Git, args: &[String]) -> Result<(String, usize), Said> {
        match args {
            [path, n, ..] => {
                let n: usize = n.parse().ok().filter(|n| *n >= 1).ok_or_else(|| hunk_usage(g))?;
                Ok((path.clone(), n - 1))
            }
            [_] => Err(hunk_usage(g)),
            [] => {
                let v = &self.changes[&pane];
                let (shown, file) = v.file().ok_or_else(refusals::no_file_shown)?;
                let list = hunk_list(g);
                if shown != list {
                    return Err(if list == List::Unstaged {
                        refusals::staged_already().into()
                    } else {
                        refusals::not_staged().into()
                    });
                }
                Ok((file.path.clone(), v.hunk))
            }
        }
    }
}

/// The list whose hunks `g` acts on.
fn hunk_list(g: Git) -> List {
    if g == Git::UnstageHunk { List::Staged } else { List::Unstaged }
}

/// How `g` names a hunk.
fn hunk_usage(g: Git) -> Said {
    refusals::usage(Theirs::code(format!("{} <file> <number>", Command::Git(g).id()))).into()
}
