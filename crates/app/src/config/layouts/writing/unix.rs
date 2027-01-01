//! Single-component operations under pinned directory descriptors.
use super::{FILE, FOLDER, Folder, Stage, read_text};
use std::ffi::CString;
use std::fs::File;
use std::io::{self, Error, ErrorKind};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

impl Folder {
    pub(super) fn layouts(config: &Path) -> io::Result<Self> {
        Self(File::open(config)?).child(FOLDER)
    }

    pub(super) fn existing(&self, name: &str) -> io::Result<Self> {
        self.open(name, libc::O_RDONLY | libc::O_DIRECTORY).map(Self)
    }
    pub(super) fn exclusive(&self, name: &str) -> io::Result<File> {
        let component = CString::new(name)?;
        // SAFETY: the component is terminated and relative to this live directory.
        if unsafe { libc::mkdirat(self.0.as_raw_fd(), component.as_ptr(), 0o755) } < 0 {
            return Err(Error::last_os_error());
        }
        Ok(self.existing(name)?.0)
    }
    pub(super) fn child(&self, name: &str) -> io::Result<Self> {
        let component = CString::new(name)?;
        // SAFETY: the descriptor is live and the component NUL-terminated.
        let result = unsafe { libc::mkdirat(self.0.as_raw_fd(), component.as_ptr(), 0o755) };
        if result < 0 {
            let error = Error::last_os_error();
            if error.kind() != ErrorKind::AlreadyExists {
                return Err(error);
            }
        }
        self.open(name, libc::O_RDONLY | libc::O_DIRECTORY).map(Self)
    }

    pub(super) fn create(&self, name: &str) -> io::Result<File> {
        self.open(name, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL)
    }

    pub(super) fn read(&self, name: &str) -> io::Result<File> {
        self.open(name, libc::O_RDONLY)
    }

    pub(super) fn check_regular_or_missing(&self, name: &str) -> io::Result<()> {
        let component = CString::new(name)?;
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: live directory descriptor, NUL-terminated single component, valid out pointer.
        let rc = unsafe {
            libc::fstatat(self.0.as_raw_fd(), component.as_ptr(), stat.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW)
        };
        if rc < 0 {
            let err = Error::last_os_error();
            return if err.kind() == ErrorKind::NotFound { Ok(()) } else { Err(err) };
        }
        // SAFETY: initialized by successful fstatat above.
        let mode = unsafe { stat.assume_init() }.st_mode & libc::S_IFMT;
        if mode == libc::S_IFREG { Ok(()) } else { Err(ErrorKind::InvalidInput.into()) }
    }

    fn open(&self, name: &str, flags: i32) -> io::Result<File> {
        let name = CString::new(name)?;
        let flags = flags | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY;
        // SAFETY: one terminated component under a live descriptor. Mode is
        // supplied even for the calls that don't create a file.
        let fd = unsafe { libc::openat(self.0.as_raw_fd(), name.as_ptr(), flags, 0o600 as libc::c_uint) };
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        // SAFETY: successful openat returns a fresh owned descriptor.
        Ok(unsafe { File::from_raw_fd(fd) })
    }

    fn remove(&self, name: &str, owned: &File) -> io::Result<()> {
        if !same_file(owned, &self.read(name)?)? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let flags = if owned.metadata()?.is_dir() { libc::AT_REMOVEDIR } else { 0 };
        let name = CString::new(name)?;
        // SAFETY: valid descriptor and a terminated component. unlinkat
        // never follows a link at the last component.
        if unsafe { libc::unlinkat(self.0.as_raw_fd(), name.as_ptr(), flags) } < 0 {
            return Err(Error::last_os_error());
        }
        Ok(())
    }
}

fn same_file(a: &File, b: &File) -> io::Result<bool> {
    let (a, b) = (a.metadata()?, b.metadata()?);
    Ok((a.dev(), a.ino()) == (b.dev(), b.ino()))
}

impl Stage {
    #[cfg(test)]
    pub(super) fn install(mut self, name: &str) -> io::Result<()> {
        self.publish(name)?;
        self.cleanup = false;
        Ok(())
    }

    pub(super) fn overwrite(mut self, name: &str) -> io::Result<()> {
        self.folder.check_regular_or_missing(name)?;
        self.rename(name, Mode::Overwrite)?;
        self.cleanup = false;
        Ok(())
    }

    pub(super) fn publish(&mut self, name: &str) -> io::Result<()> {
        self.rename(name, Mode::Create)?;
        self.name = name.into();
        self.cleanup = true;
        Ok(())
    }

    pub(super) fn replace(
        mut self,
        old: File,
        expected: &str,
        pending: super::assets::Pending,
    ) -> io::Result<Option<String>> {
        self.rename(FILE, Mode::Exchange)?;
        // A recovery copy can coexist with a successfully installed layout.
        pending.commit();
        // The exchange keeps the exact entry displaced by this operation.
        // If it wasn't the one approved, leave it beside the new layout.
        let matches = self.folder.read(&self.name).is_ok_and(|displaced| {
            same_file(&old, &displaced).unwrap_or(false) && read_text(displaced).as_deref() == Ok(expected)
        });
        if !matches || self.folder.remove(&self.name, &old).is_err() {
            return Ok(Some(self.name.clone()));
        }
        Ok(None)
    }

    fn rename(&mut self, name: &str, mode: Mode) -> io::Result<()> {
        if !same_file(&self.file, &self.folder.read(&self.name)?)? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let dir = self.folder.0.as_raw_fd();
        let (from, to) = (CString::new(self.name.as_str())?, CString::new(name)?);
        if rename_raw(dir, &from, &to, mode) < 0 {
            return Err(Error::last_os_error());
        }
        self.cleanup = false;
        // Directory sync isn't supported on every volume.
        let _ = self.folder.0.sync_all();
        Ok(())
    }
}

fn rename_raw(dir: libc::c_int, from: &CString, to: &CString, mode: Mode) -> libc::c_int {
    #[cfg(target_os = "linux")]
    {
        let flags = match mode {
            Mode::Create => libc::RENAME_NOREPLACE,
            Mode::Exchange => libc::RENAME_EXCHANGE,
            Mode::Overwrite => 0,
        };
        // SAFETY: both components are terminated, both descriptors live.
        unsafe { libc::renameat2(dir, from.as_ptr(), dir, to.as_ptr(), flags) }
    }
    #[cfg(target_os = "macos")]
    {
        // SAFETY: both components are relative to the pinned folder.
        match mode {
            Mode::Overwrite => unsafe { libc::renameat(dir, from.as_ptr(), dir, to.as_ptr()) },
            Mode::Create => unsafe { libc::renameatx_np(dir, from.as_ptr(), dir, to.as_ptr(), libc::RENAME_EXCL) },
            Mode::Exchange => unsafe { libc::renameatx_np(dir, from.as_ptr(), dir, to.as_ptr(), libc::RENAME_SWAP) },
        }
    }
}

enum Mode {
    Create,
    Exchange,
    Overwrite,
}

impl Drop for Stage {
    fn drop(&mut self) {
        if self.cleanup
            && let Err(e) = self.folder.remove(&self.name, &self.file)
        {
            eprintln!("yori-app: removing {}: {e}", self.name);
        }
    }
}
