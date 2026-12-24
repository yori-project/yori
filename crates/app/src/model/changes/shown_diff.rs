//! The diff a view shows, beyond its patch: what else it needs read (a
//! binary file's sizes, each side whole to highlight it, the lines a fold
//! hides), what those reads found, and the clicks and the wheel on the
//! diff itself. The changes view and a worktrees tab's shown worktree are both
//! a [`View`], and both go through here.

use super::{DiffLayout, GitDone, GitJob, Hit, View, sizes_asked};
use crate::language::Said;

impl View {
    /// What the file shown needs read besides its patch, each asked for
    /// once: a binary file's sizes, and each side whole, to highlight it.
    pub fn want_for_shown(&mut self) -> Vec<GitJob> {
        let mut jobs = self.want_syntax();
        if let Some(job @ GitJob::Sizes { .. }) = self.want_sizes()
            && let GitJob::Sizes { list, path, .. } = &job
            && self.blobs_asked.insert(sizes_asked(*list, path))
        {
            jobs.push(job);
        }
        jobs
    }

    /// What `job` found, if it is one a diff asks for (a fold's blob, a
    /// side to highlight, a binary file's sizes): taken in. Any other job
    /// is handed back with its result. Sizes are kept only for the
    /// repository this view shows: a file of the same path in another
    /// isn't this one's.
    pub fn on_diff_done(
        &mut self,
        job: GitJob,
        result: Result<GitDone, Said>,
    ) -> Option<(GitJob, Result<GitDone, Said>)> {
        match job {
            GitJob::Blob { id, .. } => {
                let text = result.map(|done| match done {
                    GitDone::Blob(text, cut) => (text, cut),
                    _ => (String::new(), false),
                });
                self.on_blob(&id, text);
            }
            GitJob::Syntax(ask) => self.on_syntax(ask.key, result),
            GitJob::Sizes { root, list, path, .. } => {
                let sizes = match result {
                    Ok(GitDone::Sizes(old, new)) => (old, new),
                    _ => (None, None),
                };
                if self.root() == Some(&root) {
                    self.on_sizes(list, path, sizes);
                }
            }
            other => return Some((other, result)),
        }
        None
    }

    /// A click on the diff itself: a fold opens (the blob to read for it,
    /// if it hasn't been), a big file is shown. Whether `hit` was one of
    /// those.
    pub fn diff_click(&mut self, hit: &Hit) -> Option<Option<GitJob>> {
        match hit {
            Hit::Fold(before) => Some(self.expand(*before)),
            Hit::Open => {
                if let Some(key) = self.file().map(|(list, file)| (list, file.path.clone())) {
                    self.opened.insert(key);
                }
                Some(None)
            }
            _ => None,
        }
    }

    /// Scroll the diff by `rows`, within what it has in `layout`. Whether
    /// it moved.
    pub fn scroll_diff(&mut self, rows: isize, layout: DiffLayout) -> bool {
        let most = self.rows(layout).len().saturating_sub(1);
        let next = (self.scroll as isize + rows).clamp(0, most as isize) as usize;
        std::mem::replace(&mut self.scroll, next) != next
    }
}
