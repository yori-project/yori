//! Bind a check to the worktree as last seen. Size updates alone are harmless.

use crate::language::Message;
use crate::language::messages::worktrees;
use std::path::{Path, PathBuf};
use yori_client::worktrees::{DiskSize, Facts, Head, Worktree};

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub(super) identity: Identity,
    pub(super) size: DiskSize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Identity {
    repository: PathBuf,
    pub(super) head: Head,
    made: Option<u64>,
    facts: Option<Facts>,
    pub(super) eligibility: Eligibility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Eligibility {
    Ready,
    Individual,
    Skip(Skipped),
}

/// Why a worktree is left out of a clean up of several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Skipped {
    FolderGone,
    Locked,
    ActiveTerminal,
    Unreadable,
}

impl Skipped {
    pub(super) fn why(self) -> Message {
        match self {
            Skipped::FolderGone => worktrees::folder_gone(),
            Skipped::Locked => worktrees::locked(),
            Skipped::ActiveTerminal => worktrees::active_terminal(),
            Skipped::Unreadable => worktrees::unread(),
        }
    }
}

impl Candidate {
    pub(super) fn from_worktree(repo: &Path, tree: &Worktree) -> Self {
        let identity = Identity {
            repository: repo.into(),
            head: tree.head.clone(),
            made: tree.made_at,
            facts: tree.facts().cloned(),
            eligibility: eligibility(tree),
        };
        Self { identity, size: tree.size }
    }

    pub(crate) fn ready(&self) -> bool {
        self.identity.eligibility == Eligibility::Ready
    }

    pub(super) fn individual(&self) -> bool {
        self.identity.eligibility == Eligibility::Individual
    }

    pub(super) fn refresh(&mut self, current: Option<&Self>) -> bool {
        let Some(current) = current else { return false };
        if current.identity != self.identity {
            return false;
        }
        self.size = current.size;
        true
    }
}

fn eligibility(tree: &Worktree) -> Eligibility {
    if tree.gone {
        return Eligibility::Skip(Skipped::FolderGone);
    }
    if tree.locked {
        return Eligibility::Skip(Skipped::Locked);
    }
    if !tree.terminals.is_empty() {
        return Eligibility::Skip(Skipped::ActiveTerminal);
    }
    if tree.facts().is_none() {
        return Eligibility::Skip(Skipped::Unreadable);
    }
    if tree.has_nothing_to_lose() { Eligibility::Ready } else { Eligibility::Individual }
}
