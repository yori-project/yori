//! A drop from real folders in a scratch one to a stand-in for the daemon.

use super::*;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder of a machine, by what is in it.
#[derive(Default)]
struct There {
    entries: Mutex<BTreeSet<String>>,
    /// What it refuses to take.
    refuses: Option<&'static str>,
}

impl There {
    fn with(entries: &[&str]) -> There {
        There { entries: Mutex::new(entries.iter().map(|e| e.to_string()).collect()), refuses: None }
    }

    fn add(&self, path: String) -> Result<(), Error> {
        if self.refuses == Some(path.as_str()) {
            return Err(Error::Refused("the disk is full".into()));
        }
        if !self.entries.lock().unwrap().insert(path.clone()) {
            return Err(Error::AlreadyExists(path.into()));
        }
        Ok(())
    }

    fn has(&self) -> Vec<String> {
        self.entries.lock().unwrap().iter().cloned().collect()
    }
}

impl Destination for There {
    async fn add_folder(&self, path: String) -> Result<(), Error> {
        self.add(path)
    }

    async fn add_file(&self, path: String, _: Bytes) -> Result<(), Error> {
        self.add(path)
    }
}

/// A folder of its own for a test, gone with it.
struct Scratch(PathBuf);

impl Scratch {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(files: &[(&str, usize)]) -> Scratch {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let name = format!("yori-drop-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
    let dir = Scratch(std::env::temp_dir().join(name));
    for (path, size) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![b'x'; *size]).unwrap();
    }
    dir
}

fn dropped(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|n| dir.join(n)).collect()
}

fn english(said: Option<Said>) -> String {
    said.map(|s| s.in_english()).unwrap_or_default()
}

#[tokio::test]
async fn a_taken_name_is_left_out_and_the_rest_goes_on() {
    let dir = scratch(&[("a.txt", 1), ("b.txt", 1), ("src/main.rs", 1), ("z.txt", 1)]);
    let there = There::with(&["docs/a.txt", "docs/src"]);
    let plan = plan(&dropped(dir.path(), &["a.txt", "b.txt", "src", "z.txt"]), 10, 100).unwrap();
    let outcome = send(&there, "docs", plan, 100).await;
    assert_eq!((outcome.added, outcome.taken.as_slice()), (2, &["a.txt".to_string(), "src".to_string()][..]));
    // Nothing is put in a folder that was there before.
    assert_eq!(there.has(), ["docs/a.txt", "docs/b.txt", "docs/src", "docs/z.txt"]);
    assert_eq!(english(outcome.words()), "Added 2 items · a.txt and 1 more already exist");
}

#[tokio::test]
async fn an_item_refused_doesnt_stop_the_others() {
    let dir = scratch(&[("a", 1), ("b", 1)]);
    let there = There { refuses: Some("a"), ..There::default() };
    let outcome = send(&there, "", plan(&dropped(dir.path(), &["a", "b", "gone"]), 10, 100).unwrap(), 100).await;
    assert_eq!((outcome.added, there.has()), (1, vec!["b".to_string()]));
    let failed: Vec<&str> = outcome.failed.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(failed, ["gone", "a"]);
}

#[test]
fn the_bounds_are_over_the_whole_drop() {
    let dir = scratch(&[("a", 6), ("b", 6), ("d/c", 1)]);
    let all = dropped(dir.path(), &["a", "b", "d"]);
    assert!(plan(&all[..1], 1, 10).is_ok());
    let why = |r: Result<Plan, Said>| r.err().map(|w| w.in_english()).unwrap_or_default();
    assert_eq!(why(plan(&all, 10, 12)), "a drop adds at most 256 MB: nothing was added");
    assert_eq!(why(plan(&all, 3, 100)), "a drop adds at most 500 files and folders: nothing was added");
    assert_eq!(plan(&all, 4, 13).unwrap().items.len(), 4);
}

#[tokio::test]
async fn a_file_that_grew_is_read_no_further_than_the_drops_bound() {
    let dir = scratch(&[("a", 4), ("b", 4), ("c", 4)]);
    let there = There::default();
    let plan = plan(&dropped(dir.path(), &["a", "b", "c"]), 10, 12).unwrap();
    std::fs::write(dir.path().join("b"), [b'x'; 9]).unwrap();
    let outcome = send(&there, "", plan, 12).await;
    assert_eq!((outcome.added, there.has()), (1, vec!["a".to_string()]));
    assert!(outcome.stopped.is_some());
}

#[cfg(unix)]
#[tokio::test]
async fn a_symlink_is_never_followed() {
    use std::os::unix::fs::symlink;
    let dir = scratch(&[("secret", 3), ("drop/a", 1), ("drop/b", 1)]);
    symlink(dir.path().join("secret"), dir.path().join("drop/link")).unwrap();
    let there = There::default();
    let plan = plan(&dropped(dir.path(), &["drop"]), 10, 100).unwrap();
    // Put in a planned file's place before it is read.
    std::fs::remove_file(dir.path().join("drop/b")).unwrap();
    symlink(dir.path().join("secret"), dir.path().join("drop/b")).unwrap();
    let outcome = send(&there, "", plan, 100).await;
    assert_eq!((outcome.links, outcome.added), (1, 2));
    assert_eq!(outcome.failed[0].0, "drop/b");
    assert_eq!(there.has(), ["drop", "drop/a"]);
}
