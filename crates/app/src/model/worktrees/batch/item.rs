//! One worktree of a clean up of several: what became of it, and how much
//! disk a number of them use.

use super::super::candidate::{Candidate, Eligibility};
use super::super::listing::Listing;
use super::super::rows::{disk_size, head_words, size_words};
use crate::language::messages::{words, worktrees};
use crate::language::{Message, Said, Theirs};
use std::path::PathBuf;
use yori_client::worktrees::{BranchOutcome, Removed};

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) path: PathBuf,
    pub(super) candidate: Candidate,
    pub(super) state: Outcome,
}

#[derive(Clone, Debug)]
pub(super) enum Outcome {
    Pending,
    Individual,
    Removing,
    Verify(Removed),
    Removed(Said),
    Problem(Said),
}

impl Item {
    pub(super) fn recheck(&mut self, listing: &Listing) -> bool {
        if !matches!(self.state, Outcome::Pending) {
            return false;
        }
        self.state = if !self.candidate.refresh(listing.candidates.get(&self.path)) {
            Outcome::Problem(worktrees::skipped(worktrees::folder_changed()).into())
        } else {
            match self.candidate.identity.eligibility {
                Eligibility::Ready => return true,
                Eligibility::Individual => Outcome::Individual,
                Eligibility::Skip(reason) => Outcome::Problem(worktrees::skipped(reason.why()).into()),
            }
        };
        false
    }

    pub(crate) fn head(&self) -> Said {
        head_words(&self.candidate.identity.head)
    }

    pub(crate) fn problem(&self) -> bool {
        matches!(self.state, Outcome::Individual | Outcome::Problem(_))
    }

    pub(crate) fn status(&self) -> Said {
        match &self.state {
            Outcome::Pending => size_words(self.candidate.size).into(),
            Outcome::Individual => worktrees::review_individually().into(),
            Outcome::Removing => words::removing().into(),
            Outcome::Verify(_) => worktrees::verifying().into(),
            Outcome::Removed(words) | Outcome::Problem(words) => words.clone(),
        }
    }

    pub(super) fn verify(&mut self, listing: &Listing) {
        let Outcome::Verify(removed) = &self.state else { return };
        let later = listing.list.as_ref().is_some_and(|list| !list.cut && list.is_after(removed));
        self.state = if !later {
            Outcome::Problem(worktrees::cant_verify().into())
        } else if listing.find(&self.path).is_some() {
            Outcome::Problem(worktrees::still_listed().into())
        } else {
            let removed = match &removed.branch {
                BranchOutcome::NotAsked => worktrees::removed(),
                BranchOutcome::Deleted { branch } => worktrees::removed_deleted(Theirs::name(branch)),
                BranchOutcome::Kept { branch, reason } => {
                    worktrees::removed_kept(Theirs::name(branch), Said::AsSent(reason.clone()))
                }
            };
            Outcome::Removed(removed.into())
        }
    }
}

/// The disk `items` use together, and how many of them aren't measured.
pub(super) fn total<'a>(items: impl Iterator<Item = &'a Candidate>) -> Message {
    let (bytes, unknown) = measured_sizes(items);
    let size = disk_size(bytes);
    if unknown == 0 { size } else { worktrees::and_unknown(size, unknown) }
}

/// The disk the measured of `items` use, and how many aren't measured.
pub(super) fn measured_sizes<'a>(items: impl Iterator<Item = &'a Candidate>) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut unknown = 0;
    for item in items {
        match item.size.bytes() {
            Some(n) => bytes = bytes.saturating_add(n),
            None => unknown += 1,
        }
    }
    (bytes, unknown)
}
