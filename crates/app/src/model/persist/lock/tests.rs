//! The lock, between this process's own handles: the system keeps two
//! opened files apart as it does two programs'.

use super::super::tests::Folder;
use super::*;
use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, Stdio};

#[test]
fn a_second_app_is_refused_while_the_first_has_the_folder() {
    let folder = Folder::new("lock");
    let first = StateLock::take(&folder.0).unwrap();
    assert!(StateLock::take(&folder.0).is_none());
    drop(first);
    assert!(StateLock::take(&folder.0).is_some());
}

#[test]
fn a_folder_that_refuses_locks_doesnt_stop_the_app() {
    let folder = Folder::new("no-locks");
    let file = open(&folder.0.join(LOCK_FILE)).unwrap();
    let refuses = |_: &File| Err(TryLockError::Error(std::io::ErrorKind::Unsupported.into()));
    assert!(StateLock::take_by(file, refuses).is_some());
    // Nor does one the file can't be made in.
    std::fs::remove_file(folder.0.join(LOCK_FILE)).unwrap();
    std::fs::create_dir(folder.0.join(LOCK_FILE)).unwrap();
    assert!(StateLock::take(&folder.0).is_some());
}

/// Where a program started by [`of_two_programs_started_together_one_has_the_folder`]
/// takes the lock.
const LOCKS: &str = "YORI_APP_TEST_LOCKS";

/// This test binary again, as a program that takes the lock in `folder`, says
/// whether it could, and keeps it until its input ends.
fn program_that_locks(folder: &Path) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "--nocapture",
            "model::persist::lock::tests::of_two_programs_started_together_one_has_the_folder",
        ])
        .env(LOCKS, folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn of_two_programs_started_together_one_has_the_folder() {
    if let Some(folder) = std::env::var_os(LOCKS) {
        let lock = StateLock::take(Path::new(&folder));
        println!("\nlocked: {}", lock.is_some());
        let _ = std::io::stdin().read_line(&mut String::new());
        return;
    }
    let folder = Folder::new("two-programs");
    let mut both = [program_that_locks(&folder.0), program_that_locks(&folder.0)];
    let mut had: Vec<String> = both
        .iter_mut()
        .map(|program| {
            let said = BufReader::new(program.stdout.take().unwrap()).lines().map_while(Result::ok);
            said.into_iter().find(|line| line.starts_with("locked: ")).expect("it says whether it could")
        })
        .collect();
    had.sort();
    assert_eq!(had, ["locked: false", "locked: true"]);
    for program in &mut both {
        drop(program.stdin.take());
        program.wait().unwrap();
    }
    assert!(StateLock::take(&folder.0).is_some(), "the system lets go as they end");
}
