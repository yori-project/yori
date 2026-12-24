//! `snippets.toml` on disk: read with the rest of the folder, and changed
//! one snippet at a time, never over a file that can't be read.

use super::MAX_FILE;
use super::files::{NewFile, links_to_nothing, read, write_atomic};
use crate::model::snippets::{Change, FILE, Snippet, apply, new_id, parse};
use std::path::Path;

/// The snippets of the folder `config`, saying what's wrong in `problems`: a
/// file that can't be read, or isn't snippets, leaves `last`.
pub(super) fn load(config: &Path, last: &[Snippet], problems: &mut Vec<String>) -> Vec<Snippet> {
    let text = match text_of(&config.join(FILE)) {
        Ok(text) => text,
        Err(why) => {
            problems.push(format!("{FILE}: {why}"));
            return last.to_vec();
        }
    };
    match parse(&text) {
        Ok(parsed) => {
            problems.extend(parsed.problems.into_iter().map(|p| format!("{FILE} {p}")));
            parsed.snippets
        }
        Err(problem) => {
            problems.push(format!("{FILE} {problem}"));
            last.to_vec()
        }
    }
}

/// Make `change` in the folder `config`'s file, as it is now.
pub(super) fn change(config: &Path, change: &Change) -> Result<(), String> {
    let path = config.join(FILE);
    let text = text_of(&path).map_err(|why| format!("{FILE}: {why}"))?;
    let new = apply(&text, change, &new_id()?)?;
    // The next read would refuse it, and every change after that.
    if new.len() as u64 > MAX_FILE {
        return Err(format!("{FILE} would be over {} KiB, the most that is read", MAX_FILE >> 10));
    }
    write_atomic(&path, new.as_bytes(), NewFile::OwnerOnly).map_err(|e| format!("writing {FILE}: {e}"))
}

/// The file's text: empty when there is none yet.
fn text_of(path: &Path) -> Result<String, String> {
    match read(path)? {
        None if links_to_nothing(path) => Err("it links to a file that isn't there".into()),
        text => Ok(text.unwrap_or_default()),
    }
}
