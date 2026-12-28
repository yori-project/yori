//! The lock, between this process's own handles: the system keeps two
//! opened files apart as it does two programs'.

use super::super::tests::Folder;
use super::*;

#[test]
fn a_second_app_is_refused_while_the_first_has_the_folder() {
    let folder = Folder::new("lock");
    let first = StateLock::take(&folder.0, Duration::ZERO).unwrap();
    let refused = StateLock::take(&folder.0, Duration::from_millis(60)).unwrap_err();
    assert_eq!(refused.to_string(), "Yori is already running");
    drop(first);
    assert!(StateLock::take(&folder.0, Duration::ZERO).is_ok());
}

#[test]
fn a_start_while_an_app_is_closing_waits_for_it() {
    let folder = Folder::new("closing");
    let closing = StateLock::take(&folder.0, Duration::ZERO).unwrap();
    let still = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let held = still.clone();
    let end = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        held.store(false, std::sync::atomic::Ordering::SeqCst);
        drop(closing);
    });
    let lock = StateLock::take(&folder.0, CLOSES_WITHIN);
    assert!(lock.is_ok() && !still.load(std::sync::atomic::Ordering::SeqCst), "only once it has let go");
    end.join().unwrap();
}

#[test]
fn a_folder_that_refuses_locks_doesnt_stop_the_app() {
    let folder = Folder::new("no-locks");
    let file = open(&folder.0.join(LOCK_FILE)).unwrap();
    let refuses = |_: &File| Err(TryLockError::Error(std::io::ErrorKind::Unsupported.into()));
    assert!(StateLock::take_by(file, Duration::ZERO, refuses).is_ok());
    // Nor does one the file can't be made in.
    std::fs::remove_file(folder.0.join(LOCK_FILE)).unwrap();
    std::fs::create_dir(folder.0.join(LOCK_FILE)).unwrap();
    assert!(StateLock::take(&folder.0, Duration::ZERO).is_ok());
}
