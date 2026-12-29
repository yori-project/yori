//! Opening a layout's file on Unix.

use crate::model::layouts::{FILE, Wrong};
use std::fs::File;
use std::io::ErrorKind;
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

/// The file in the layout's `folder`, which may itself be a link: from the
/// opened folder, so that it is that folder's whatever takes its place, and
/// never through a link. Neither waits: not on a FIFO, nor a terminal.
pub(super) fn layout_file(folder: &Path) -> Result<File, Wrong> {
    let folder = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NONBLOCK).open(folder);
    let folder = folder.map_err(|e| wrong(&e))?;
    let name = std::ffi::CString::new(FILE).map_err(Wrong::cant_read)?;
    let flags = libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY;
    // SAFETY: a valid folder's fd and a NUL-terminated name.
    let fd = unsafe { libc::openat(folder.as_raw_fd(), name.as_ptr(), flags) };
    if fd < 0 {
        return Err(wrong(&std::io::Error::last_os_error()));
    }
    // SAFETY: a fresh fd, ours alone.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) }.into())
}

/// What the system's `error` says of a file that couldn't be opened.
fn wrong(error: &std::io::Error) -> Wrong {
    match error.raw_os_error() {
        Some(libc::ELOOP) => Wrong::link(),
        // A socket can't be opened.
        Some(libc::ENXIO | libc::EOPNOTSUPP) => Wrong::not_a_file(),
        _ if error.kind() == ErrorKind::NotFound => Wrong::gone(),
        _ => Wrong::cant_read(error),
    }
}
