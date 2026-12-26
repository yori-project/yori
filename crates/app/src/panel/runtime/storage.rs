//! A private, single-writer directory. The snapshot includes all fields
//! so clearing a draft is different from never having saved one.
use super::Snapshot;
use crate::language::{Message, messages::extensions as says};
pub(super) mod store;
pub(super) mod vault;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const MAX_FILE: u64 = 2 * 1024 * 1024;
/// Between a file's name and the hash that names its copy.
const KEPT: &str = ".kept-";

pub(super) type Result<T> = std::result::Result<T, Message>;
pub(super) struct Directory {
    root: PathBuf,
    _lock: File,
}

impl Directory {
    pub fn lock(root: PathBuf) -> Result<Self> {
        let created = fs::DirBuilder::new().mode(0o700).create(&root);
        if let Err(e) = created
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(says::files_unopened());
        }
        let meta = root.symlink_metadata().map_err(|_| says::files_unopened())?;
        // SAFETY: geteuid has no arguments or side effects.
        if !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
            return Err(says::files_unopened());
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(root.join("writer"))
            .map_err(|_| says::files_unopened())?;
        if !lock.metadata().map_err(|_| says::files_unopened())?.is_file() {
            return Err(says::files_unopened());
        }
        lock.try_lock().map_err(|why| match why {
            std::fs::TryLockError::WouldBlock => says::open_elsewhere(),
            std::fs::TryLockError::Error(_) => says::files_unopened(),
        })?;
        Ok(Self { root, _lock: lock })
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let file =
            match OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(self.path(name))
            {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                result => result.map_err(|_| says::files_unopened())?,
            };
        let meta = file.metadata().map_err(|_| says::files_unopened())?;
        if !meta.is_file() || meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
            return Err(says::files_unopened());
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE + 1).read_to_end(&mut bytes).map_err(|_| says::files_unopened())?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(says::files_unopened());
        }
        Ok(Some(bytes))
    }

    pub fn replace(&self, name: &str, bytes: &[u8], mode: u32, check: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        let pending = self.path("pending");
        self.remove("pending")?;
        let mut file =
            OpenOptions::new().write(true).create_new(true).mode(mode).open(&pending).map_err(|_| says::not_saved())?;
        file.write_all(bytes).and_then(|_| file.sync_all()).map_err(|_| says::not_saved())?;
        drop(file);
        if let Err(e) = check(&pending) {
            self.remove("pending")?;
            return Err(e);
        }
        fs::rename(pending, self.path(name)).map_err(|_| says::not_saved())?;
        self.sync()
    }

    pub fn remove(&self, name: &str) -> Result<()> {
        match fs::remove_file(self.path(name)) {
            Ok(()) => self.sync(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(says::not_saved()),
        }
    }

    fn rename(&self, from: &str, to: &str) -> Result<()> {
        fs::rename(self.path(from), self.path(to)).map_err(|_| says::not_saved())?;
        self.sync()
    }

    fn sync(&self) -> Result<()> {
        File::open(&self.root).and_then(|f| f.sync_all()).map_err(|_| says::not_saved())
    }
}

#[cfg(test)]
mod tests;
