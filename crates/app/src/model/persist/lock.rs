//! One app at a time keeps the saved state: `window-state.lock`, locked
//! while the app runs. The system lets go of it if the app dies.

use std::fs::{File, TryLockError};
use std::path::Path;

/// The file that is locked. It holds nothing.
pub const LOCK_FILE: &str = "window-state.lock";

/// The state's folder is this app's until it is dropped.
#[derive(Debug)]
pub struct StateLock(
    /// None where the folder can't be locked.
    Option<File>,
);

impl StateLock {
    /// Lock `folder`: none while another app has it. A folder that can't be
    /// locked (some network drives) doesn't stop the app: it goes on
    /// without, saying so in the log.
    pub fn take(folder: &Path) -> Option<StateLock> {
        match open(&folder.join(LOCK_FILE)) {
            Ok(file) => StateLock::take_by(file, File::try_lock),
            Err(e) => Some(StateLock::without(&e)),
        }
    }

    fn take_by(file: File, try_lock: impl FnOnce(&File) -> Result<(), TryLockError>) -> Option<StateLock> {
        match try_lock(&file) {
            Ok(()) => Some(StateLock(Some(file))),
            Err(TryLockError::Error(e)) => Some(StateLock::without(&e)),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    fn without(why: &std::io::Error) -> StateLock {
        eprintln!("yori-app: {LOCK_FILE} can't be locked, so a second Yori wouldn't be noticed by it: {why}");
        StateLock(None)
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        // Closing the file would leave it locked while a program being
        // started just now still has a copy of its handle.
        if let Some(Err(e)) = self.0.as_ref().map(File::unlock) {
            eprintln!("yori-app: unlocking {LOCK_FILE}: {e}");
        }
    }
}

fn open(path: &Path) -> std::io::Result<File> {
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests;
