//! What is wrong with a catalog: said by a harness build of its test
//! catalog, and of a person's own icon by `model::own_icons`.

use super::MAX_ENTRIES;
use std::fmt;
use std::path::PathBuf;

/// One thing wrong with a catalog, the rest of it read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The catalog's file can't be read.
    File {
        /// Where it is.
        path: PathBuf,
        /// What went wrong.
        why: String,
    },
    /// An entry past [`MAX_ENTRIES`], not read.
    TooMany {
        /// The entry's.
        id: String,
    },
    /// A second entry with one id: the first is kept.
    Twice {
        /// The one both have.
        id: String,
    },
    /// An entry's icon isn't drawn: its own mark is.
    Icon {
        /// The entry's.
        id: String,
        /// The icon's file, as the entry names it.
        file: String,
        /// Which bound it breaks.
        why: String,
    },
}

/// In English, for the log and for tests.
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::File { path, why } => write!(f, "{}: {why}", path.display()),
            Problem::TooMany { id } => write!(f, "the catalog has at most {MAX_ENTRIES} entries: {id} isn't read"),
            Problem::Twice { id } => write!(f, "{id} is in the catalog twice: the first is kept"),
            Problem::Icon { id, file, why } => write!(f, "{id}: its icon {file} isn't drawn, {why}: its own mark is"),
        }
    }
}
