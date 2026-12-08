//! The changes a view asks git to make, one after another, and what they said.

use super::{GitJob, List, View};
use yori_client::git::Write;
use yori_client::git::diff::{self, Change, Direction};

/// The most changes waiting their turn in one view.
pub(super) const MAX_WRITES: usize = 16;

/// The last thing a change said, for the view's own line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// It worked.
    pub ok: bool,
    /// What happened, or git's reason.
    pub text: String,
}
impl View {
    /// A change is waiting or running.
    pub fn busy(&self) -> bool {
        self.writing.is_some() || !self.writes.is_empty()
    }

    /// Queue `write`: the job to run now, if nothing else runs.
    pub fn queue(&mut self, write: Write) -> Result<Option<GitJob>, String> {
        let Some(root) = self.root().cloned() else { return Err("the changes haven't been read yet".into()) };
        super::super::git_actions::may_queue(self, &write)?;
        if self.writing.is_none() {
            self.writing = Some(write.clone());
            return Ok(Some(GitJob::Write { root, write }));
        }
        if self.writes.len() >= MAX_WRITES {
            return Err("git is still doing what you asked: wait a moment".into());
        }
        self.writes.push_back(write);
        Ok(None)
    }

    /// A change came back: what it said, and what to run next (the next
    /// change waiting, and a read).
    pub fn on_written(&mut self, result: Result<String, String>) -> Vec<GitJob> {
        let done = self.writing.take();
        self.written += 1;
        if let Some(Write::Action(action)) = &done {
            super::super::git_actions::on_done(self, action, &result);
        }
        self.said = Some(match (&done, &result) {
            // Its outcome is said under the header, with Run in a terminal.
            (Some(Write::Action(_)), _) => Said { ok: true, text: String::new() },
            (Some(Write::Commit(_)), Ok(id)) => {
                self.message.clear();
                self.editing = false;
                Said { ok: true, text: if id.is_empty() { "Committed".into() } else { format!("Committed {id}") } }
            }
            (Some(Write::Switch { branch, .. }), Ok(_)) => Said { ok: true, text: format!("Switched to {branch}") },
            (_, Ok(_)) => Said { ok: true, text: String::new() },
            (_, Err(why)) => Said { ok: false, text: why.clone() },
        });
        if self.said.as_ref().is_some_and(|s| s.ok && s.text.is_empty()) {
            self.said = None;
        }
        let mut jobs = Vec::new();
        if let (Some(write), Some(root)) = (self.writes.pop_front(), self.root().cloned()) {
            self.writing = Some(write.clone());
            jobs.push(GitJob::Write { root, write });
        }
        jobs.extend(self.want_read());
        jobs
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
        // Its patch is checked against the blobs as last read: one built
        // before the last change shows would be refused.
        if self.busy() || self.read_of != self.written {
            return Err("git is still making the last change: stage the next hunk once it shows".into());
        }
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
        let mut paths = vec![file.path.clone()];
        match list {
            List::Unstaged | List::Conflicts => Ok(Write::StageFile(paths)),
            List::Staged => {
                if let Some(from) = &file.from
                    && file.change == Change::Renamed
                {
                    paths.push(from.clone());
                }
                Ok(Write::UnstageFile(paths))
            }
            List::Branch | List::WorkingTree => Err("committed changes can't be staged".into()),
        }
    }
}
