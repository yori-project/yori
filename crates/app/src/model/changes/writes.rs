//! The changes a view asks git to make, one after another, and what they said.

use super::queued::Queued;
use super::{GitJob, List, View};
use crate::language::Said;
use yori_client::git::Write;
use yori_client::git::diff::{self, Change, Direction, FileDiff};

/// The most changes waiting their turn in one view.
pub(super) const MAX_WRITES: usize = 16;

/// The last thing a change said, for the view's own line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteLine {
    /// It worked.
    pub ok: bool,
    /// What happened, or git's reason.
    pub text: Said,
}
impl View {
    /// A change is waiting or running.
    pub fn busy(&self) -> bool {
        self.writing.is_some() || !self.writes.is_empty()
    }

    /// Queue `change`: the job to run now, if nothing else runs.
    pub fn queue(&mut self, change: impl Into<Queued>) -> Result<Option<GitJob>, String> {
        let change = change.into();
        let Some(root) = self.root().cloned() else { return Err("the changes haven't been read yet".into()) };
        if let Queued::Write(write) = &change {
            super::super::git_actions::may_queue(self, write)?;
        }
        if self.writing.is_none() {
            self.writing = Some(change.clone());
            return Ok(Some(change.job(root)));
        }
        if self.writes.len() >= MAX_WRITES {
            return Err("git is still doing what you asked: wait a moment".into());
        }
        self.writes.push_back(change);
        Ok(None)
    }

    /// A change came back, with what it said (the words of a list's
    /// passed-over files, a commit's id) or why it failed: what to run
    /// next (the next change waiting, and a read).
    pub fn on_written(&mut self, result: Result<String, String>) -> Vec<GitJob> {
        let done = self.writing.take();
        self.written += 1;
        if let Some(Queued::Write(Write::Action(action))) = &done {
            super::super::git_actions::on_done(self, action, &result);
        }
        self.said = self.said_of(done.as_ref(), &result);
        let mut jobs = Vec::new();
        if let (Some(next), Some(root)) = (self.writes.pop_front(), self.root().cloned()) {
            self.writing = Some(next.clone());
            jobs.push(next.job(root));
        }
        jobs.extend(self.want_read());
        jobs
    }

    /// What the view's own line says once `done` came back with `result`:
    /// a commit's id (its message cleared), a switch's branch, a list's
    /// passed-over files, git's reason.
    fn said_of(&mut self, done: Option<&Queued>, result: &Result<String, String>) -> Option<WriteLine> {
        Some(match (done, result) {
            // Its outcome is said under the header, with Run in a terminal.
            (Some(Queued::Write(Write::Action(_))), _) => return None,
            (Some(Queued::Write(Write::Commit(_))), Ok(id)) => {
                self.message.clear();
                self.editing = false;
                WriteLine {
                    ok: true,
                    text: if id.is_empty() { "Committed".into() } else { format!("Committed {id}").into() },
                }
            }
            (Some(Queued::Write(Write::Switch { branch, .. })), Ok(_)) => {
                WriteLine { ok: true, text: format!("Switched to {branch}").into() }
            }
            // Files passed over were not staged as asked.
            (Some(Queued::List(..)), Ok(words)) if !words.is_empty() => {
                WriteLine { ok: false, text: words.clone().into() }
            }
            (_, Ok(_)) => return None,
            (_, Err(why)) => WriteLine { ok: false, text: why.clone().into() },
        })
    }

    /// Whether a hunk's patch can be built now, to `verb` it ("stage",
    /// "discard"): it is checked against the blob ids as last read, which a
    /// patch built before the last change shows would not match.
    pub(super) fn hunk_ready(&self, verb: &str) -> Result<(), String> {
        if self.busy() || self.read_of != self.written {
            return Err(format!("git is still making the last change: {verb} the next hunk once it shows"));
        }
        Ok(())
    }

    /// The change that stages (or, from the staged list, unstages) hunk
    /// `index` (from 0) of `path`: its patch, checked against the
    /// file as read.
    pub fn hunk_write(&self, list: List, path: &str, index: usize) -> Result<Write, String> {
        let direction = match list {
            List::Unstaged => Direction::Stage,
            List::Staged => Direction::Unstage,
            List::Branch | List::Conflicts | List::WorkingTree => {
                return Err(super::super::git_actions::no_hunks_of(list).into());
            }
        };
        self.hunk_ready("stage")?;
        let file = self.files(list).iter().find(|f| f.path == path).ok_or_else(|| format!("{path} isn't listed"))?;
        if file.binary {
            return Err("a binary file is staged whole: stage the file".into());
        }
        let patch = diff::hunk_patch(file, index)
            .ok_or_else(|| format!("{path} has {} hunks, not {}", file.hunks.len(), index + 1))?;
        let (Some(old), Some(new)) = (&file.old_id, &file.new_id) else {
            return Err(format!("{path} has nothing to stage by hunk: stage the file"));
        };
        Ok(match direction {
            Direction::Stage => Write::Hunk {
                patch,
                path: file.path.clone(),
                direction,
                index_id: old.clone(),
                work_id: Some(new.clone()),
                raw: file.change == Change::New,
            },
            Direction::Unstage => Write::Hunk {
                patch,
                path: file.path.clone(),
                direction,
                index_id: new.clone(),
                work_id: None,
                raw: false,
            },
        })
    }

    /// The change that stages `path` (from the not-staged list) or unstages
    /// it (from the staged list), whole.
    pub fn file_write(&self, list: List, path: &str) -> Result<Write, String> {
        let file = self.files(list).iter().find(|f| f.path == path).ok_or_else(|| format!("{path} isn't listed"))?;
        if list == List::Unstaged && super::stage_all::is_own_repository(file) {
            return Err(super::stage_all::own_repository(file));
        }
        match list {
            List::Unstaged | List::Conflicts => Ok(Write::StageFile(written_paths(list, file))),
            List::Staged => Ok(Write::UnstageFile(written_paths(list, file))),
            List::Branch | List::WorkingTree => Err("committed changes can't be staged".into()),
        }
    }
}

/// The paths a file of `list` stages or unstages, its checkbox's and
/// Stage all's alike: its own; and, unstaging a rename, the name it had,
/// which the rename took out of the index. A copy's source and a Not
/// staged rename's old name stay as they are.
pub(super) fn written_paths(list: List, file: &FileDiff) -> Vec<String> {
    let old = file.from.as_ref().filter(|_| list == List::Staged && file.change == Change::Renamed);
    [&file.path].into_iter().chain(old).cloned().collect()
}
