//! A binary file's sizes: asked for, kept and said in place of its diff.

use super::{GitJob, List, View, sides};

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

/// "binary, 2.3 MB → 2.4 MB", or "binary" until its sizes are known.
pub(super) fn binary_note(sizes: Option<(Option<u64>, Option<u64>)>) -> String {
    match sizes {
        Some((Some(a), Some(b))) => format!("binary, {} → {}: not shown", bytes(a), bytes(b)),
        Some((None, Some(b))) => format!("binary, new, {}: not shown", bytes(b)),
        Some((Some(a), None)) => format!("binary, {}, deleted: not shown", bytes(a)),
        _ => "binary: not shown".into(),
    }
}

/// A size as people read it: `512 B`, `2.3 KB`, `2.4 MB`.
pub(super) fn bytes(n: u64) -> String {
    match n {
        0..1_000 => format!("{n} B"),
        1_000..1_000_000 => format!("{:.1} KB", n as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", n as f64 / 1e6),
        _ => format!("{:.1} GB", n as f64 / 1e9),
    }
}
