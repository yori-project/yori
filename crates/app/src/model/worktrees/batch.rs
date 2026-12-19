//! Bulk cleanup belongs to one tab. A fresh list can narrow the review,
//! never add worktrees or turn a refusal into a forced removal.

use super::NotRemoved;
use super::listing::Listing;
use super::rows::head_words;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use yori_client::worktrees::{BranchOutcome, ComparedWith, DiskSize, Head, Removal, Removed, Worktree, disk_size};

/// Actions specific to selecting and reviewing multiple worktrees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Show all linked worktrees.
    All,
    /// Only show worktrees eligible for bulk cleanup.
    Ready,
    /// Check all eligible rows.
    SelectReady,
    /// Uncheck all rows.
    Clear,
    /// Toggle the checkbox for this folder.
    Toggle(PathBuf),
    /// Recheck the selection before asking for confirmation.
    Review,
    /// Toggle merged branch deletion.
    Branches,
    /// Start non-forced removal of the reviewed worktrees.
    Confirm,
    /// Cancel review or dismiss results.
    Close,
    /// The scrollable list in the review dialog.
    Scroll,
}

/// A path can be reused or switched to another branch between reads.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    repository: PathBuf,
    head: Head,
    made: Option<u64>,
    base: String,
    commit: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    identity: Identity,
    size: DiskSize,
}

impl Candidate {
    pub(super) fn from_worktree(repo: &Path, tree: &Worktree) -> Option<Self> {
        if tree.locked || tree.gone || !tree.terminals.is_empty() || !tree.has_nothing_to_lose() {
            return None;
        }
        let ComparedWith::MergeBase { branch, commit, .. } = &tree.facts()?.compared_with else { return None };
        let identity = Identity {
            repository: repo.into(),
            head: tree.head.clone(),
            made: tree.made_at,
            base: branch.clone(),
            commit: commit.clone(),
        };
        Some(Self { identity, size: tree.size })
    }

    fn refresh(&mut self, listing: &Listing, path: &Path) -> bool {
        let Some(current) = listing.ready.get(path) else { return false };
        if current.identity != self.identity {
            return false;
        }
        self.size = current.size;
        true
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Batch {
    pub(crate) ready_only: bool,
    pub(crate) checked: BTreeMap<PathBuf, Candidate>,
    pub(crate) review: Option<Review>,
}

impl Batch {
    pub(crate) fn toggle(&mut self, listing: &Listing, path: PathBuf) {
        if let Some(candidate) = listing.ready.get(&path)
            && self.checked.remove(&path).is_none()
        {
            self.checked.insert(path, candidate.clone());
        }
    }

    pub(crate) fn total(&self) -> String {
        total(self.checked.values())
    }

    pub(crate) fn refresh(&mut self, listing: &Listing) {
        self.checked.retain(|path, candidate| candidate.refresh(listing, path));
        if let Some(review) = &mut self.review {
            review.refresh(listing);
        }
    }

    pub(crate) fn open(&mut self, from: u64) {
        let items = self
            .checked
            .iter()
            .map(|(path, candidate)| Item { path: path.clone(), candidate: candidate.clone(), state: Outcome::Pending })
            .collect();
        self.review = Some(Review { items, phase: Phase::Checking(from), delete_branches: false, scroll: 0 });
    }
}

fn total<'a>(items: impl Iterator<Item = &'a Candidate>) -> String {
    let mut bytes = 0u64;
    let mut unknown = 0;
    for item in items {
        match item.size.bytes() {
            Some(n) => bytes = bytes.saturating_add(n),
            None => unknown += 1,
        }
    }
    if unknown == 0 { disk_size(bytes) } else { format!("{} + {unknown} unknown", disk_size(bytes)) }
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

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) path: PathBuf,
    candidate: Candidate,
    state: Outcome,
}

#[derive(Clone, Debug)]
enum Outcome {
    Pending,
    Removing,
    Verify(Removed),
    Removed(String),
    Problem(String),
}

impl Item {
    fn recheck(&mut self, listing: &Listing) -> bool {
        if !matches!(self.state, Outcome::Pending) {
            return false;
        }
        if self.candidate.refresh(listing, &self.path) {
            return true;
        }
        self.state = Outcome::Problem("Skipped · changed or no longer ready".into());
        false
    }

    pub(crate) fn head(&self) -> String {
        head_words(&self.candidate.identity.head)
    }

    pub(crate) fn problem(&self) -> bool {
        matches!(self.state, Outcome::Problem(_))
    }

    pub(crate) fn status(&self) -> String {
        match &self.state {
            Outcome::Pending => super::rows::size_words(self.candidate.size),
            Outcome::Removing => "Removing…".into(),
            Outcome::Verify(_) => "Verifying…".into(),
            Outcome::Removed(words) | Outcome::Problem(words) => words.clone(),
        }
    }

    fn verify(&mut self, listing: &Listing) {
        let Outcome::Verify(removed) = &self.state else { return };
        let later = listing.list.as_ref().is_some_and(|list| !list.cut && list.is_after(removed));
        self.state = if !later {
            Outcome::Problem("Could not verify removal".into())
        } else if listing.find(&self.path).is_some() {
            Outcome::Problem("Still listed".into())
        } else {
            Outcome::Removed(match &removed.branch {
                BranchOutcome::NotAsked => "Removed".into(),
                BranchOutcome::Deleted { branch } => format!("Removed · deleted {branch}"),
                BranchOutcome::Kept { branch, reason } => format!("Removed · kept {branch} ({reason})"),
            })
        }
    }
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

    pub(crate) fn pending(&self) -> usize {
        self.pending_items().count()
    }

    fn pending_items(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| matches!(i.state, Outcome::Pending))
    }

    pub(crate) fn total(&self) -> String {
        total(self.pending_items().map(|i| &i.candidate))
    }

    pub(crate) fn has_branches(&self) -> bool {
        self.pending_items().any(|i| matches!(i.candidate.identity.head, Head::Branch(_)))
    }

    pub(crate) fn removed(&self) -> usize {
        self.items.iter().filter(|i| matches!(i.state, Outcome::Removed(_))).count()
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

    fn stop_pending(&mut self, why: &str) {
        for item in &mut self.items {
            if matches!(item.state, Outcome::Pending) {
                item.state = Outcome::Problem(format!("Skipped · {why}"));
            }
        }
    }

    pub(crate) fn unverified(&mut self, why: &str) {
        self.stop_pending(why);
        for item in &mut self.items {
            if matches!(item.state, Outcome::Verify(_)) {
                item.state = Outcome::Problem(format!("Unverified · {why}"));
            }
        }
        self.phase = Phase::Done;
    }

    pub(crate) fn answer(&mut self, result: Result<Removed, NotRemoved>) {
        let Phase::Removing(index) = self.phase else { return };
        self.items[index].state = match result {
            Ok(removed) => Outcome::Verify(removed),
            Err(NotRemoved::Refused(why)) => Outcome::Problem(format!("Refused · {why}")),
            Err(NotRemoved::Unanswered(why)) => {
                self.stop_pending("connection interrupted");
                Outcome::Problem(format!("Unconfirmed · {why}"))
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
