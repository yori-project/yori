//! Bulk cleanup belongs to one tab. A fresh list can narrow the review,
//! never add worktrees or turn a refusal into a forced removal.

mod item;

pub(crate) use item::Item;
use item::{Outcome, measured_sizes, total};

use super::NotRemoved;
use super::candidate::{Candidate, Identity};
use super::listing::Listing;
use super::rows::disk_size;
use crate::language::messages::{words, worktrees};
use crate::language::{Message, Said, Theirs};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use yori_client::worktrees::{Head, Removal, Removed};

/// Actions specific to selecting and reviewing multiple worktrees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Show all linked worktrees.
    All,
    /// Only show Ready worktrees.
    Ready,
    /// Add every Ready row.
    SelectReady,
    /// Uncheck all rows.
    Clear,
    /// Toggle the checkbox for this folder.
    Toggle(PathBuf),
    /// Recheck the selection before asking for confirmation.
    Review,
    /// Open the normal confirmation for this specific checked folder.
    Individual(Individual),
    /// Toggle merged branch deletion.
    Branches,
    /// Start non-forced removal of the reviewed worktrees.
    Confirm,
    /// Cancel review or dismiss results.
    Close,
    /// The scrollable list in the review dialog.
    Scroll,
}

/// A rendered shortcut must not follow a later change to the selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Individual {
    pub(crate) path: PathBuf,
    identity: Box<Identity>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Batch {
    pub(crate) ready_only: bool,
    pub(crate) checked: BTreeMap<PathBuf, Candidate>,
    pub(crate) review: Option<Review>,
}

impl Batch {
    pub(crate) fn toggle(&mut self, listing: &Listing, path: PathBuf) {
        if let Some(candidate) = listing.candidates.get(&path)
            && self.checked.remove(&path).is_none()
        {
            self.checked.insert(path, candidate.clone());
        }
    }

    pub(crate) fn select_ready(&mut self, listing: &Listing) {
        self.checked
            .extend(listing.candidates.iter().filter(|(_, item)| item.ready()).map(|(p, c)| (p.clone(), c.clone())));
    }

    pub(crate) fn total(&self) -> Message {
        total(self.checked.values())
    }

    pub(crate) fn refresh(&mut self, listing: &Listing) {
        self.checked.retain(|path, candidate| candidate.refresh(listing.candidates.get(path)));
        if let Some(review) = &mut self.review {
            review.refresh(listing);
        }
    }

    pub(crate) fn next_individual(&self, listing: &Listing) -> Option<Individual> {
        if listing.problem.is_some() || self.checked.is_empty() {
            return None;
        }
        match &self.review {
            Some(review) if review.phase != Phase::Done => return None,
            None if !self.checked.values().all(Candidate::individual) => return None,
            _ => {}
        }
        let path = listing
            .rows()
            .iter()
            .filter_map(|r| r.line())
            .map(|line| &line.path)
            .find(|path| self.checked.get(*path).is_some_and(Candidate::individual))?;
        let candidate = self.checked.get(path)?;
        if candidate.identity != listing.candidates.get(path)?.identity {
            return None;
        }
        if let Some(review) = &self.review
            && !review.individuals().any(|item| item.path == *path)
        {
            return None;
        }
        Some(Individual { path: path.clone(), identity: Box::new(candidate.identity.clone()) })
    }

    pub(crate) fn close_review(&mut self) {
        let Some(review) = self.review.take() else { return };
        if review.phase != Phase::Done {
            return;
        }
        let retained: BTreeSet<_> = review.individuals().map(|item| &item.path).collect();
        self.checked.retain(|path, _| retained.contains(path));
    }

    pub(crate) fn snapshot(&self, listing: &Listing) -> Review {
        let items = listing
            .rows()
            .iter()
            .filter_map(|row| {
                let path = &row.line()?.path;
                let candidate = self.checked.get(path)?.clone();
                Some(Item { path: path.clone(), candidate, state: Outcome::Pending })
            })
            .collect();
        Review { items, phase: Phase::Checking(listing.fresh_from()), delete_branches: false, scroll: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Checking(u64),
    Review,
    Removing(usize),
    Verifying(u64),
    Done,
}

#[derive(Clone, Debug)]
pub(crate) struct Review {
    pub(crate) items: Vec<Item>,
    pub(crate) phase: Phase,
    pub(crate) delete_branches: bool,
    pub(crate) scroll: usize,
}

impl Review {
    pub(crate) const ROW: f32 = 56.0;
    pub(crate) const PAD: f32 = 22.0;
    pub(crate) const HEAD: f32 = 65.0;
    pub(crate) const FOOT: f32 = 85.0;
    pub(crate) const FIXED: f32 = Self::HEAD + Self::FOOT + 2.0 * Self::PAD;
    pub(crate) const MARGIN: f32 = 8.0;

    pub(crate) fn visible(&self, height: f32) -> usize {
        let capacity = ((height - Self::FIXED - 2.0 * Self::MARGIN) / Self::ROW).floor().max(1.0);
        self.items.len().min(capacity as usize)
    }

    pub(crate) fn scroll_by(&mut self, rows: isize, height: f32) -> bool {
        let last = self.items.len() - self.visible(height);
        let next = self.scroll.min(last).saturating_add_signed(rows).min(last);
        std::mem::replace(&mut self.scroll, next) != next
    }

    fn individuals(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| matches!(item.state, Outcome::Individual))
    }

    pub(crate) fn summary(&self) -> Message {
        let individual = self.individuals().count();
        let skipped = self.items.len() - self.pending() - individual;
        let mut summary = worktrees::ready_size(self.total());
        if individual > 0 {
            summary = words::joined(summary, worktrees::to_review(individual as u64));
        }
        if skipped > 0 {
            summary = words::joined(summary, worktrees::skipped_count(skipped as u64));
        }
        summary
    }

    pub(crate) fn pending(&self) -> usize {
        self.pending_items().count()
    }

    fn pending_items(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| matches!(i.state, Outcome::Pending))
    }

    pub(crate) fn total(&self) -> Message {
        total(self.pending_items().map(|i| &i.candidate))
    }

    pub(crate) fn has_branches(&self) -> bool {
        self.pending_items().any(|i| matches!(i.candidate.identity.head, Head::Branch(_)))
    }

    pub(crate) fn removed(&self) -> usize {
        self.removed_candidates().count()
    }

    fn removed_candidates(&self) -> impl Iterator<Item = &Candidate> {
        self.items.iter().filter(|item| matches!(item.state, Outcome::Removed(_))).map(|item| &item.candidate)
    }

    pub(crate) fn result(&self) -> Message {
        let removed = self.removed();
        let count = worktrees::removed_of(Theirs::number(removed), Theirs::number(self.items.len()));
        if removed == 0 {
            return count;
        }
        let (bytes, unknown) = measured_sizes(self.removed_candidates());
        if unknown == removed as u64 {
            return words::joined(count, worktrees::size_unknown());
        }
        let estimate = words::joined(count, worktrees::freed(disk_size(bytes)));
        if unknown == 0 { estimate } else { words::joined(estimate, worktrees::sizes_unknown(unknown)) }
    }

    pub(crate) fn busy(&self) -> bool {
        matches!(self.phase, Phase::Removing(_) | Phase::Verifying(_))
    }

    pub(crate) fn current(&self) -> Option<&Path> {
        let Phase::Removing(index) = self.phase else { return None };
        Some(&self.items[index].path)
    }

    fn refresh(&mut self, listing: &Listing) {
        match self.phase {
            Phase::Checking(from) | Phase::Verifying(from) if !listing.is_fresh(from) => return,
            Phase::Done => return,
            _ => {}
        }
        if let Some(why) = &listing.problem {
            if self.current().is_some() {
                self.stop_pending(why);
            } else {
                self.unverified(why);
            }
            return;
        }
        if matches!(self.phase, Phase::Verifying(_)) {
            for item in &mut self.items {
                item.verify(listing);
            }
            self.phase = Phase::Done;
            return;
        }
        for item in &mut self.items {
            item.recheck(listing);
        }
        if matches!(self.phase, Phase::Checking(_) | Phase::Review) {
            self.phase = if self.pending() == 0 { Phase::Done } else { Phase::Review };
        }
    }

    fn stop_pending(&mut self, why: &Said) {
        for item in &mut self.items {
            if matches!(item.state, Outcome::Pending) {
                item.state = Outcome::Problem(worktrees::skipped(why.clone()).into());
            }
        }
    }

    pub(crate) fn unverified(&mut self, why: &Said) {
        self.stop_pending(why);
        for item in &mut self.items {
            if matches!(item.state, Outcome::Verify(_)) {
                item.state = Outcome::Problem(worktrees::unverified(why.clone()).into());
            }
        }
        self.phase = Phase::Done;
    }

    pub(crate) fn answer(&mut self, result: Result<Removed, NotRemoved>) {
        let Phase::Removing(index) = self.phase else { return };
        self.items[index].state = match result {
            Ok(removed) => Outcome::Verify(removed),
            Err(NotRemoved::Refused(why)) => Outcome::Problem(worktrees::refused(why).into()),
            Err(NotRemoved::Unanswered(why)) => {
                self.stop_pending(&worktrees::interrupted().into());
                Outcome::Problem(worktrees::unconfirmed(why).into())
            }
        };
    }

    /// Called only on confirmation or the preceding item's answer.
    pub(crate) fn advance(&mut self, listing: &Listing) -> Option<(PathBuf, Removal)> {
        let start = match self.phase {
            Phase::Review => 0,
            Phase::Removing(i) => i + 1,
            _ => return None,
        };
        for (index, item) in self.items.iter_mut().enumerate().skip(start) {
            if !item.recheck(listing) {
                continue;
            }
            self.phase = Phase::Removing(index);
            item.state = Outcome::Removing;
            let delete_branch = self.delete_branches && matches!(item.candidate.identity.head, Head::Branch(_));
            return Some((item.path.clone(), Removal { force: false, delete_branch }));
        }
        self.phase = Phase::Verifying(listing.fresh_from());
        None
    }
}
