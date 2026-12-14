//! Every file written beside the one it replaces and renamed over it (two
//! folders exchanged in one rename), and what a crashed earlier install
//! left beside them cleared. Its own module as the rule that nothing is
//! ever half replaced.

use super::{WORK_PREFIX, at};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Exchange `a` and `b` (files or folders) in one rename, both of which
/// must exist, on the same file system.
pub fn swap(a: &Path, b: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let c = |p: &Path| {
            std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::other("a path with a NUL in it"))
        };
        let (a, b) = (c(a)?, c(b)?);
        #[cfg(target_os = "macos")]
        // SAFETY: both are NUL-terminated paths that outlive the call.
        let done = unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) };
        #[cfg(target_os = "linux")]
        // SAFETY: both are NUL-terminated paths that outlive the call.
        let done =
            unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_EXCHANGE) };
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let done = {
            let _ = (a, b);
            return Err(io::Error::from(io::ErrorKind::Unsupported));
        };
        if done == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
    #[cfg(not(unix))]
    {
        let _ = (a, b);
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// When this process's install began: what crashed installs left before
/// then is theirs to clear.
pub(super) fn run_started() -> SystemTime {
    static STARTED: std::sync::OnceLock<SystemTime> = std::sync::OnceLock::new();
    *STARTED.get_or_init(SystemTime::now)
}

/// Whether process `pid` exists (signal 0: nothing is delivered, the
/// kernel only says whether it could be).
fn process_exists(pid: i32) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: kill(2) with signal 0 sends nothing.
        pid > 0
            && (unsafe { libc::kill(pid, 0) } == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

/// Remove what crashed installs left in `dir`: entries named
/// `<prefix><pid>-<n>` made before this install began by a process that
/// no longer runs. Anything else, and anything it can't remove, is left.
pub(super) fn clear_leftovers(dir: &Path, prefix: &str) {
    let started = run_started();
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(prefix)) else { continue };
        let Some(pid) = rest.split('-').next().and_then(|p| p.parse::<i32>().ok()) else { continue };
        if pid as u32 == std::process::id() || process_exists(pid) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = path.symlink_metadata() else { continue };
        if !meta.modified().is_ok_and(|m| m < started) {
            continue;
        }
        let _ = if meta.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
}

/// A folder of its own beside what's installed, removed (with whatever is
/// left in it) when dropped. Its name starts with a dot.
pub(super) struct Scratch {
    pub(super) path: PathBuf,
}

impl Scratch {
    pub(super) fn new(beside: &Path) -> io::Result<Scratch> {
        for n in 0..100 {
            let path = beside.join(format!("{WORK_PREFIX}{}-{n}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Scratch { path }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(at("making", &path)(e)),
            }
        }
        Err(io::Error::other(format!("couldn't make a folder to work in, in {}", beside.display())))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// A file beside `dest`, with a name that starts with a dot, removed when
/// dropped unless it has been renamed into place.
struct Beside {
    path: PathBuf,
    placed: bool,
}

impl Beside {
    fn new(dest: &Path) -> io::Result<(Beside, std::fs::File)> {
        let dir = dest.parent().ok_or_else(|| io::Error::other(format!("{} has no folder", dest.display())))?;
        std::fs::create_dir_all(dir).map_err(at("making", dir))?;
        let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let prefix = format!(".{name}.new-");
        clear_leftovers(dir, &prefix);
        for n in 0..100 {
            let path = dir.join(format!("{prefix}{}-{n}", std::process::id()));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((Beside { path, placed: false }, file)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(at("writing", dest)(e)),
            }
        }
        Err(io::Error::other(format!("couldn't make a file to write {} with", dest.display())))
    }

    fn place(mut self, dest: &Path, mode: u32) -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(mode)).map_err(at("writing", dest))?;
        }
        #[cfg(not(unix))]
        let _ = mode;
        std::fs::rename(&self.path, dest).map_err(at("replacing", dest))?;
        self.placed = true;
        Ok(())
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        if !self.placed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Write `bytes` to `dest`, beside it first and then renamed over it, with
/// `mode` from before its first byte, so a private file is never readable by
/// others while it is written.
pub(super) fn write_into_place(dest: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    use std::io::Write as _;
    let (temp, mut file) = Beside::new(dest)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.set_permissions(std::fs::Permissions::from_mode(mode)).map_err(at("writing", dest))?;
    }
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(at("writing", dest))?;
    drop(file);
    temp.place(dest, mode)
}

/// Copy the executable `from` to `dest`, beside it first and then renamed
/// over it, so whatever runs the old one keeps running it.
pub(super) fn copy_into_place(from: &Path, dest: &Path) -> io::Result<()> {
    let mut source = std::fs::File::open(from).map_err(at("reading", from))?;
    let (temp, mut file) = Beside::new(dest)?;
    io::copy(&mut source, &mut file).and_then(|_| file.sync_all()).map_err(at("writing", dest))?;
    drop(file);
    temp.place(dest, 0o755)
}

/// Copy the executable `from` to a new file `dest`.
pub(super) fn copy_executable(from: &Path, dest: &Path) -> io::Result<()> {
    std::fs::copy(from, dest).map_err(at("copying the app to", dest))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755)).map_err(at("writing", dest))?;
    }
    Ok(())
}
