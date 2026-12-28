//! What was dropped, as it is on this machine: which files and folders are
//! copied, and their bytes.

use super::{too_many_bytes, too_many_items};
use crate::bridge::answers::as_sent;
use crate::language::Said;
use crate::language::messages::files;
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// What a drop copies, each folder before what is in it.
#[derive(Default)]
pub(super) struct Plan {
    pub(super) items: Vec<Item>,
    /// How many symlinks are left out.
    pub(super) links: usize,
    /// What can't be read, and why.
    pub(super) unread: Vec<(String, Said)>,
    bytes: u64,
}

/// One file or folder to copy.
pub(super) struct Item {
    /// Its path in the folder dropped on.
    pub(super) path: String,
    pub(super) local: PathBuf,
    pub(super) kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    File,
    Folder,
}

/// Everything in `sources`, or why it is too much: more than `most_items`,
/// or more than `most_bytes` in all.
pub(super) fn plan(sources: &[PathBuf], most_items: usize, most_bytes: u64) -> Result<Plan, Said> {
    let mut plan = Plan::default();
    // Last in, first out: a folder's entries come right after it, by name.
    let mut waiting: Vec<(PathBuf, String)> = Vec::new();
    for source in sources.iter().rev() {
        waiting.extend(named(source, ""));
    }
    while let Some((local, path)) = waiting.pop() {
        match plan.add(&local, &path) {
            Ok(inside) => waiting.extend(inside),
            Err(why) => plan.unread.push((path, as_sent(why))),
        }
        if plan.items.len() > most_items {
            return Err(too_many_items());
        }
        if plan.bytes > most_bytes {
            return Err(too_many_bytes());
        }
    }
    Ok(plan)
}

impl Plan {
    /// Add what is at `local`, to be called `path`: what is in it, last first.
    fn add(&mut self, local: &Path, path: &str) -> io::Result<Vec<(PathBuf, String)>> {
        let meta = std::fs::symlink_metadata(local)?;
        let item = |kind| Item { path: path.to_string(), local: local.to_path_buf(), kind };
        if meta.file_type().is_symlink() {
            self.links += 1;
        } else if meta.is_file() {
            self.bytes = self.bytes.saturating_add(meta.len());
            self.items.push(item(Kind::File));
        } else if meta.is_dir() {
            let mut entries = std::fs::read_dir(local)?.collect::<io::Result<Vec<_>>>()?;
            entries.sort_by_key(|e| std::cmp::Reverse(e.file_name()));
            self.items.push(item(Kind::Folder));
            return Ok(entries.iter().filter_map(|e| named(&e.path(), &format!("{path}/"))).collect());
        }
        Ok(Vec::new())
    }
}

/// `local` and its path under `folder`. A name that isn't UTF-8 is copied
/// under the nearest one that is.
fn named(local: &Path, folder: &str) -> Option<(PathBuf, String)> {
    let name = local.file_name()?.to_string_lossy();
    Some((local.to_path_buf(), format!("{folder}{name}")))
}

/// The bytes of the regular file at `path`, none if it has more than `most`.
/// A symlink put in its place since it was planned is refused, not followed.
pub(super) fn read_no_link(path: &Path, most: u64) -> Result<Option<Vec<u8>>, Said> {
    let file = open_no_link(path).map_err(as_sent)?;
    if !file.metadata().map_err(as_sent)?.is_file() {
        return Err(files::not_a_file().into());
    }
    let mut bytes = Vec::new();
    file.take(most.saturating_add(1)).read_to_end(&mut bytes).map_err(as_sent)?;
    Ok((bytes.len() as u64 <= most).then_some(bytes))
}

#[cfg(unix)]
fn open_no_link(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    // Not waiting either: a FIFO put there would hold the drop for ever.
    OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)
}

#[cfg(windows)]
fn open_no_link(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
    // Opens the link itself, which `read_no_link` then finds is no file.
    OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)
}
