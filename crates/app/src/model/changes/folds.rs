//! Folded unchanged lines opened: the blobs read for them.

use super::{GitJob, View, WriteLine};
use crate::language::Said;
use crate::language::messages::changes;

/// The most blobs kept for folded lines, per view.
const MAX_BLOBS: usize = 8;
impl View {
    /// Expand the fold before hunk `before` of the file shown: the blob to
    /// read for it, if it hasn't been.
    pub fn expand(&mut self, before: usize) -> Option<GitJob> {
        let (list, file) = self.file()?;
        let (path, id) = (file.path.clone(), file.old_id.clone()?);
        self.expanded.insert((list, path, before));
        if self.blobs.contains_key(&id) || !self.blobs_asked.insert(id.clone()) {
            return None;
        }
        Some(GitJob::Blob { root: self.root()?.clone(), id })
    }

    /// A blob came back.
    pub fn on_blob(&mut self, id: &str, result: Result<(String, bool), Said>) {
        self.blobs_asked.remove(id);
        match result {
            Ok((text, cut)) => {
                if self.blobs.len() >= MAX_BLOBS
                    && let Some(old) = self.blobs.keys().next().cloned()
                {
                    self.blobs.remove(&old);
                }
                self.blobs.insert(id.to_string(), (text.lines().map(str::to_string).collect(), cut));
                self.version += 1;
            }
            Err(why) => self.said = Some(WriteLine { ok: false, text: changes::cant_read_lines(why).into() }),
        }
    }
}
