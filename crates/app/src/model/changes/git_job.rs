//! What the changes view asks git to do on a machine, and what comes back.

use super::List;
use super::syntax;
use crate::language::messages::changes;
use crate::language::{Said, Theirs};
use std::path::PathBuf;
use yori_client::git::changes::Side;
use yori_client::git::{Branches, ChangesRead, Compare, Discard, ListWrite, Listed, NotDiscarded, Write};

/// Something git is asked to do on a machine for the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitJob {
    /// Read a changes view's diffs in `folder`.
    Changes {
        /// The folder (absolute, on that machine).
        folder: PathBuf,
        /// What it compares.
        compare: Compare,
    },
    /// Change the repository at `root`.
    Write {
        /// Its top folder.
        root: PathBuf,
        /// What.
        write: Write,
    },
    /// Stage or unstage a list of files in the repository at `root`.
    List {
        /// Its top folder.
        root: PathBuf,
        /// The files, as the read named them, and whether they are staged
        /// or unstaged.
        write: ListWrite,
    },
    /// Discard a file's or a hunk's not-staged changes in the repository at `root`.
    Discard {
        /// Its top folder.
        root: PathBuf,
        /// What, checked against the read it came from.
        discard: Discard,
    },
    /// Read a blob's text, for folded lines.
    Blob {
        /// The repository's top folder.
        root: PathBuf,
        /// The blob.
        id: String,
    },
    /// How big a binary file's two sides are.
    Sizes {
        /// The repository's top folder.
        root: PathBuf,
        /// The list the file is in, where its sizes are kept.
        list: List,
        /// The file.
        path: String,
        /// Its old side.
        old: Side,
        /// Its new side.
        new: Side,
    },
    /// Read one side of a file whole and highlight it.
    Syntax(syntax::SideAsk),
    /// List the branches, for the branch switcher.
    Branches {
        /// A folder in the repository.
        folder: PathBuf,
    },
}

/// What a [`GitJob`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitDone {
    /// A changes read.
    Changes(ChangesRead),
    /// A change made, and what git said it made (a commit's short id).
    Written(String),
    /// A list staged or unstaged, and what was passed over.
    Listed(Listed),
    /// A discard made, or why it wasn't.
    Discarded(Result<(), NotDiscarded>),
    /// A blob's text, and whether it was cut.
    Blob(String, bool),
    /// A binary file's two sizes.
    Sizes(Option<u64>, Option<u64>),
    /// One side of a file, highlighted or why not.
    Syntax(syntax::SideSyntax),
    /// The branches (`None`: not a repository).
    Branches(Option<Branches>),
}

impl GitDone {
    /// What is said of an answer that isn't to the question asked.
    pub fn unexpected(&self) -> Said {
        changes::unexpected(Theirs::error(format!("{self:?}"))).into()
    }
}
