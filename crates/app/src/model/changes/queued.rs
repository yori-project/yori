//! What a changes view's queue holds: each change it asks git to make,
//! run one after another.

use super::GitJob;
use std::path::PathBuf;
use yori_client::git::{Discard, ListWrite, Write};

/// One change waiting its turn, or running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Queued {
    /// A file, a hunk, a commit, a branch or a git menu action.
    Write(Write),
    /// Stage all (of Not staged) or Unstage all (of Staged).
    List(ListWrite),
    /// A file's or a hunk's discard.
    Discard(Discard),
}

impl Queued {
    /// The job that makes it in the repository at `root`.
    pub(super) fn job(self, root: PathBuf) -> GitJob {
        match self {
            Queued::Write(write) => GitJob::Write { root, write },
            Queued::List(write) => GitJob::List { root, write },
            Queued::Discard(discard) => GitJob::Discard { root, discard },
        }
    }
}

impl From<Write> for Queued {
    fn from(write: Write) -> Queued {
        Queued::Write(write)
    }
}

impl From<ListWrite> for Queued {
    fn from(write: ListWrite) -> Queued {
        Queued::List(write)
    }
}

impl From<Discard> for Queued {
    fn from(discard: Discard) -> Queued {
        Queued::Discard(discard)
    }
}
