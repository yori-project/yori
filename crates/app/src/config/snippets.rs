//! `snippets.toml` on disk: read with the rest of the folder, and changed
//! one snippet at a time, never over a file that can't be read.

use super::MAX_FILE;
use super::files::{NewFile, links_to_nothing, read, write_atomic};
use crate::language::messages::{config as says, snippets};
use crate::language::{Said, Theirs};
use crate::model::snippets::{Change, FILE, Snippet, apply, new_id, parse};
use std::path::Path;

/// The snippets of the folder `config`, saying what's wrong in `problems`: a
/// file that can't be read, or isn't snippets, leaves `last`.
pub(super) fn load(config: &Path, last: &[Snippet], problems: &mut Vec<Said>) -> Vec<Snippet> {
    let text = match text_of(&config.join(FILE)) {
        Ok(text) => text,
        Err(why) => {
            problems.push(says::of_file(Theirs::path(FILE), why).into());
            return last.to_vec();
        }
    };
    match parse(&text) {
        Ok(parsed) => {
            problems.extend(parsed.problems.into_iter().map(|p| p.of(FILE)));
            parsed.snippets
        }
        Err(problem) => {
            problems.push(problem.of(FILE));
            last.to_vec()
        }
    }
}

/// Make `change` in the folder `config`'s file, as it is now.
pub(super) fn change(config: &Path, change: &Change) -> Result<(), Said> {
    let path = config.join(FILE);
    let text = text_of(&path).map_err(|why| says::of_file(Theirs::path(FILE), why))?;
    let new = apply(&text, change, &new_id()?)?;
    // The next read would refuse it, and every change after that.
    if new.len() as u64 > MAX_FILE {
        return Err(snippets::file_too_big(Theirs::path(FILE), Theirs::number(MAX_FILE >> 10)).into());
    }
    write_atomic(&path, new.as_bytes(), NewFile::OwnerOnly)
        .map_err(|e| says::cant_write(Theirs::path(FILE), Theirs::error(e)).into())
}

/// The file's text: empty when there is none yet.
fn text_of(path: &Path) -> Result<String, Said> {
    match read(path)? {
        None if links_to_nothing(path) => Err(says::link_to_nothing().into()),
        text => Ok(text.unwrap_or_default()),
    }
}
