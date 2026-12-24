//! One file of the config folder, read whole within a bound, and written
//! whole or not at all.

use super::MAX_FILE;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

/// Who may read a file that is new.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NewFile {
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

/// A config file's text, read as [`read_bytes`] does: an error when it is
/// over [`MAX_FILE`] or isn't UTF-8.
pub(super) fn read(path: &Path) -> Result<Option<String>, String> {
    let Some(bytes) = read_bytes(path, MAX_FILE)? else { return Ok(None) };
    String::from_utf8(bytes).map(Some).map_err(|_| "it isn't UTF-8 text".into())
}

/// The text of a file the app may make: empty when there is none yet, and an
/// error where it is missing only for now.
pub(super) fn text_of(path: &Path) -> Result<String, String> {
    match read(path)? {
        None if links_to_nothing(path) => Err("it links to a file that isn't there".into()),
        text => Ok(text.unwrap_or_default()),
    }
}

/// What a file holds: `None` when there isn't one; an error when it isn't a
/// regular file (a FIFO, a device, a folder: never waited on), can't be read
/// or is over `limit` bytes. Never blocks: it opens without waiting, and
/// refuses anything but a regular file before reading a byte.
pub(super) fn read_bytes(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, String> {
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
        Err(e) => return Err(format!("can't read it: {e}")),
    };
    // Of what was opened, so nothing can swap it for a FIFO in between.
    match file.metadata() {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err("it isn't a regular file, so it isn't read".into()),
        Err(e) => return Err(format!("can't read it: {e}")),
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(|e| format!("can't read it: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("it's over {} KiB, so it isn't read", limit >> 10));
    }
    Ok(Some(bytes))
}

/// Whether `path`, or a folder on the way to it, is a link to something
/// that isn't there: a file that is missing only for now (a drive not
/// mounted), not one never written.
pub(super) fn links_to_nothing(path: &Path) -> bool {
    path.ancestors().any(|at| at.is_symlink() && !at.exists())
}

/// Write `bytes` to `path` whole or not at all: to a new file beside it,
/// flushed to disk, then renamed over it. Through a link, the file it
/// points at is replaced, so the link stays. A file already there keeps
/// its permissions; a new one gets `new`'s.
pub(super) fn write_atomic(path: &Path, bytes: &[u8], new: NewFile) -> std::io::Result<()> {
    let target = match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(path)?,
        _ => path.to_path_buf(),
    };
    let dir = target.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir)?;
    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("settings.toml");
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = (|| {
        let mut file = new.options().open(&temp)?;
        if let Ok(old) = std::fs::metadata(&target) {
            file.set_permissions(old.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, &target)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written?;
    // The rename itself, on disk too (best effort: not every system can).
    if let Ok(d) = std::fs::File::open(&dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
