//! One file of the config folder, read whole within a bound, and written
//! whole or not at all.

use super::MAX_FILE;
use crate::language::messages::config as says;
use crate::language::{Said, Theirs};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

/// Who may read a file that is new.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NewFile {
    /// Whoever the person's system lets read their files.
    Usual,
    /// This user only, on Unix: it may hold what they'd rather keep.
    OwnerOnly,
}

impl NewFile {
    /// How the file is made: never one that is there already.
    pub(super) fn options(self) -> std::fs::OpenOptions {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        if self == NewFile::OwnerOnly {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        options
    }
}

/// A config file's text: `None` when there isn't one; an error when it
/// isn't a regular file (a FIFO, a device, a folder: never waited on),
/// can't be read, is over [`MAX_FILE`] or isn't UTF-8. Never blocks: it
/// opens without waiting, and refuses anything but a regular file before
/// reading a byte.
pub(super) fn read(path: &Path) -> Result<Option<String>, Said> {
    let Some(bytes) = read_raw(path, MAX_FILE).map_err(|e| e.said(MAX_FILE))? else { return Ok(None) };
    String::from_utf8(bytes).map(Some).map_err(|_| says::not_utf8().into())
}

/// The text of a file the app may make: empty when there is none yet, and an
/// error where it is missing only for now.
pub(super) fn text_of(path: &Path) -> Result<String, String> {
    let Some(bytes) = read_bytes(path, MAX_FILE)? else {
        return if links_to_nothing(path) {
            Err("it links to a file that isn't there".into())
        } else {
            Ok(String::new())
        };
    };
    String::from_utf8(bytes).map_err(|_| "it isn't UTF-8 text".into())
}

/// What a file holds: `None` when there isn't one; an error when it isn't a
/// regular file (a FIFO, a device, a folder: never waited on), can't be read
/// or is over `limit` bytes.
pub(crate) fn read_bytes(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, String> {
    read_raw(path, limit).map_err(|e| e.english(limit))
}

enum ReadError {
    CantRead(std::io::Error),
    NotAFile,
    TooBig,
}

impl ReadError {
    fn said(self, limit: u64) -> Said {
        match self {
            ReadError::CantRead(e) => says::cant_read(Theirs::error(e)).into(),
            ReadError::NotAFile => says::not_a_file().into(),
            ReadError::TooBig => says::too_big(Theirs::number(limit >> 10)).into(),
        }
    }

    fn english(self, limit: u64) -> String {
        match self {
            ReadError::CantRead(e) => format!("can't read it: {e}"),
            ReadError::NotAFile => "it isn't a regular file".into(),
            ReadError::TooBig => format!("it's over {} KiB, so it isn't read", limit >> 10),
        }
    }
}

fn read_raw(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, ReadError> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = match options.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ReadError::CantRead(e)),
    };
    // Of what was opened, so nothing can swap it for a FIFO in between.
    match file.metadata() {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(ReadError::NotAFile),
        Err(e) => return Err(ReadError::CantRead(e)),
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(ReadError::CantRead)?;
    if bytes.len() as u64 > limit {
        return Err(ReadError::TooBig);
    }
    Ok(Some(bytes))
}

/// Whether `path`, or a folder on the way to it, is a link to something
/// that isn't there: a file that is missing only for now (a drive not
/// mounted), not one never written.
pub(crate) fn links_to_nothing(path: &Path) -> bool {
    path.ancestors().any(|at| at.is_symlink() && !at.exists())
}

/// Write `bytes` to `path` whole or not at all: to a new file beside it,
/// flushed to disk, then renamed over it. Through a link, the file it
/// points at is replaced, so the link stays. A file already there keeps
/// its permissions; a new one gets `new`'s.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8], new: NewFile) -> std::io::Result<()> {
    let target = led_to(path)?;
    let temp = write_beside(&target, bytes, new)?;
    put_in_place(&temp, &target)
}

/// Whether `path` is a file with nothing in it, or isn't there: words can be
/// put there without losing any. An error where it is no regular file, or a
/// link to nothing.
pub(super) fn holds_nothing(path: &Path) -> Result<bool, Said> {
    match std::fs::metadata(path) {
        Ok(there) if there.is_file() => Ok(there.len() == 0),
        Ok(_) => Err(says::not_a_file().into()),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(says::cant_read(Theirs::error(e)).into()),
        Err(_) if links_to_nothing(path) => Err(says::link_to_nothing().into()),
        Err(_) => Ok(true),
    }
}

/// Write `bytes` to `path` whole or not at all, unless words have come to be
/// there: those stay. Where `path` was empty, or its file system has no hard
/// links, words saved there between the last look and the rename are lost.
pub(super) fn write_where_nothing_is(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let target = led_to(path)?;
    let temp = write_beside(&target, bytes, NewFile::Usual)?;
    // A hard link fails where the name is taken; a rename would replace it.
    if std::fs::hard_link(&temp, &target).is_err() && holds_nothing(&target).unwrap_or(false) {
        return put_in_place(&temp, &target);
    }
    std::fs::remove_file(&temp)?;
    sync_folder_of(&target);
    Ok(())
}

/// The file `path` stands for: what it points at, for a link.
fn led_to(path: &Path) -> std::io::Result<PathBuf> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(path),
        _ => Ok(path.to_path_buf()),
    }
}

/// A candidate name only. Exclusive creation establishes ownership.
pub(super) fn temporary_name() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(std::io::Error::other)?;
    Ok(format!(".yori-{:032x}.tmp", u128::from_ne_bytes(bytes)))
}

/// `bytes` in a new file beside `target`, on disk, with its permissions if it
/// is there and `new`'s if not. Its folder is made if need be.
pub(super) fn write_beside(target: &Path, bytes: &[u8], new: NewFile) -> std::io::Result<PathBuf> {
    let dir = target.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let temp = dir.join(temporary_name()?);
    let mut file = new.options().open(&temp)?;
    let mut write = move || {
        if let Ok(old) = std::fs::metadata(target) {
            file.set_permissions(old.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()
    };
    match write() {
        Ok(()) => Ok(temp),
        Err(e) => {
            let _ = std::fs::remove_file(&temp);
            Err(e)
        }
    }
}

/// Rename `temp` over `target`.
pub(super) fn put_in_place(temp: &Path, target: &Path) -> std::io::Result<()> {
    if let Err(e) = std::fs::rename(temp, target) {
        let _ = std::fs::remove_file(temp);
        return Err(e);
    }
    sync_folder_of(target);
    Ok(())
}

/// The name of `file` on disk too (best effort: not every system can).
pub(super) fn sync_folder_of(file: &Path) {
    if let Some(Ok(folder)) = file.parent().map(std::fs::File::open) {
        let _ = folder.sync_all();
    }
}
