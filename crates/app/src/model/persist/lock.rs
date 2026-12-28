//! One app at a time keeps the saved state: `window-state.lock`, locked
//! while the app runs. The system lets go of it if the app dies.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

/// The file that is locked. It holds nothing.
pub const LOCK_FILE: &str = "window-state.lock";

/// How long a start waits for an app that is closing, which holds the lock
/// until its last save is on the disk and its threads have ended.
pub const CLOSES_WITHIN: Duration = Duration::from_secs(5);

/// How often a start that waits tries again.
const TRY_EVERY: Duration = Duration::from_millis(25);

/// The state's folder is this app's until it is dropped.
#[derive(Debug)]
pub struct StateLock(
    /// None where the folder can't be locked.
    Option<File>,
);

/// Another app has the state's folder.
#[derive(Debug, PartialEq, Eq)]
pub struct HeldElsewhere;

impl std::fmt::Display for HeldElsewhere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Yori is already running")
    }
}

impl StateLock {
    /// Lock `folder`, waiting up to `wait` while another app has it. A
    /// folder that can't be locked (some network drives) doesn't stop the
    /// app: it goes on without, saying so in the log.
    pub fn take(folder: &Path, wait: Duration) -> Result<StateLock, HeldElsewhere> {
        match open(&folder.join(LOCK_FILE)) {
            Ok(file) => StateLock::take_by(file, wait, File::try_lock),
            Err(e) => Ok(StateLock::without(&e)),
        }
    }

    fn take_by(
        file: File,
        wait: Duration,
        mut try_lock: impl FnMut(&File) -> Result<(), TryLockError>,
    ) -> Result<StateLock, HeldElsewhere> {
        let started = Instant::now();
        loop {
            match try_lock(&file) {
                Ok(()) => return Ok(StateLock(Some(file))),
                Err(TryLockError::Error(e)) => return Ok(StateLock::without(&e)),
                Err(TryLockError::WouldBlock) if started.elapsed() >= wait => return Err(HeldElsewhere),
                Err(TryLockError::WouldBlock) => std::thread::sleep(TRY_EVERY),
            }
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
