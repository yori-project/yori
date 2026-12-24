//! A binary file's sizes: asked for, kept and said in place of its diff.

use super::{GitJob, List, View, sides};
use crate::language::Message;
use crate::language::messages::changes;
use crate::model::viewer::size_words;

impl View {
    /// The sizes of the binary file shown to ask for, if they aren't known.
    pub fn want_sizes(&self) -> Option<GitJob> {
        let (list, file) = self.file()?;
        if !file.binary || self.sizes.contains_key(&(list, file.path.clone())) {
            return None;
        }
        let (old, new) = sides::sides(list, file);
        Some(GitJob::Sizes { root: self.root()?.clone(), list, path: file.path.clone(), old, new })
    }

    /// A binary file's sizes came: kept under the list and path they were
    /// asked for, whichever file is shown now.
    pub fn on_sizes(&mut self, list: List, path: String, sizes: (Option<u64>, Option<u64>)) {
        self.blobs_asked.remove(&sizes_asked(list, &path));
        self.sizes.insert((list, path), sizes);
    }
}

/// How a binary file's sizes, asked for, are noted in [`View::blobs_asked`].
pub(super) fn sizes_asked(list: List, path: &str) -> String {
    format!("sizes:{list:?}:{path}")
}

/// "binary, 2.3 MB → 2.4 MB: not shown", or "binary: not shown" until its
/// sizes are known.
pub(super) fn binary_note(sizes: Option<(Option<u64>, Option<u64>)>) -> Message {
    match sizes {
        Some((Some(before), Some(after))) => changes::binary_sizes(size_words(before), size_words(after)),
        Some((None, Some(size))) => changes::binary_new(size_words(size)),
        Some((Some(size), None)) => changes::binary_deleted(size_words(size)),
        _ => changes::binary_unsized(),
    }
}
