//! The state a merge had to guess about, set aside before it is written
//! over: `window-state.<save>.json`, the newest [`KEPT`] of them.

use super::launch::Replaced;
use super::stamp::is_save;
use super::store::write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How many are kept.
const KEPT: usize = 3;

/// Where `replaced` is kept in `folder`.
pub(super) fn place(folder: &Path, replaced: &Replaced) -> PathBuf {
    folder.join(format!("window-state.{}.json", replaced.save))
}

/// Keep `replaced` in `folder`, and only the newest beside it.
pub(super) fn set_aside(folder: &Path, replaced: &Replaced) -> std::io::Result<()> {
    let path = place(folder, replaced);
    write(&path, &replaced.text)?;
    // It is kept: too many beside it cost nothing but their room.
    let removing = |what: &Path, e| eprintln!("yori-app: removing states set aside, at {}: {e}", what.display());
    let others = others_newest_first(folder, &path).unwrap_or_else(|e| {
        removing(folder, e);
        Vec::new()
    });
    for old in others.into_iter().skip(KEPT - 1) {
        std::fs::remove_file(&old).unwrap_or_else(|e| removing(&old, e));
    }
    Ok(())
}

/// The states set aside in `folder` but `path`, the newest first.
fn others_newest_first(folder: &Path, path: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut others: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if is_set_aside(&entry.file_name().to_string_lossy()) && entry.path() != path {
            others.push((entry.metadata()?.modified()?, entry.path()));
        }
    }
    others.sort();
    Ok(others.into_iter().rev().map(|(_, path)| path).collect())
}

/// Whether [`place`] names files so.
fn is_set_aside(name: &str) -> bool {
    name.strip_prefix("window-state.").and_then(|rest| rest.strip_suffix(".json")).is_some_and(is_save)
}
