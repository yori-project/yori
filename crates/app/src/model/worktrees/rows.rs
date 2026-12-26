//! What a worktrees tab's list says: each
//! repository that has a linked worktree, then its worktrees, each a
//! card, initially biggest first. Every word comes from the facts the
//! daemon sent. Nothing here is worked out that the daemon tells: a
//! worktree it couldn't read says git's reason in place of its counts,
//! one it couldn't compare is never "nothing to lose", and one it hasn't
//! measured yet says so in place of a size (D27).

use crate::language::messages::{changes, files, words, worktrees};
use crate::language::{Message, Said, Theirs};
use crate::model::machines::seen_short;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use yori_client::TerminalId;
use yori_client::history::words::Local;
use yori_client::worktrees::{AgainstDefault, ComparedWith, DiskSize, Head, Repository, State, Worktree, Worktrees};

/// How many letters of a detached commit's id are shown.
const SHORT_ID: usize = 7;

/// Above the list's rows: the tab's title and its line of words, with
/// the pane's padding above them and under the rows.
pub const LIST_HEAD: f32 = 132.0;
/// A repository's heading in the list: how tall it is.
pub const REPOSITORY: f32 = 30.0;
/// A worktree's card: two lines with a checkbox and Clean up.
pub const CARD: f32 = 68.0;
/// Between a card and what follows it.
pub const CARD_GAP: f32 = 4.0;

/// A size on disk in words: "104 MB", "19.2 GB"; "measuring…" while its
/// daemon measures it; "size unknown" once the daemon has said it
/// couldn't.
pub fn size_words(size: DiskSize) -> Message {
    match size {
        DiskSize::Known(bytes) => disk_size(bytes),
        DiskSize::Measuring => worktrees::measuring(),
        DiskSize::Unknown => worktrees::size_unknown(),
    }
}

/// `bytes` on disk: whole megabytes under a gigabyte ("104 MB"), one
/// decimal from a gigabyte ("19.2 GB"), in powers of 1000, rounded to the
/// nearest.
pub(super) fn disk_size(bytes: u64) -> Message {
    const MB: u64 = 1_000_000;
    const TENTH_OF_A_GB: u64 = 100 * MB;
    let megabytes = bytes.saturating_add(MB / 2) / MB;
    if megabytes < 1000 {
        return files::megabytes(Theirs::number(megabytes));
    }
    let tenths = bytes.saturating_add(TENTH_OF_A_GB / 2) / TENTH_OF_A_GB;
    files::gigabytes(Theirs::number(format!("{}.{}", tenths / 10, tenths % 10)))
}

/// A mark on a worktree's card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Git has it locked.
    Locked,
    /// Its folder is gone; git still keeps its record.
    FolderGone,
    /// No commit the default branch lacks, nothing uncommitted.
    NothingToLose,
}

impl Mark {
    /// The mark's words.
    pub fn words(self) -> Message {
        match self {
            Mark::Locked => worktrees::locked(),
            Mark::FolderGone => worktrees::folder_gone(),
            Mark::NothingToLose => worktrees::nothing_to_lose(),
        }
    }
}

/// When something happened: the sidebar's coarse age, and the exact time
/// for its tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Age {
    /// "2d ago".
    pub short: Said,
    /// "2026-11-14 10:02:07".
    pub exact: String,
}

impl Age {
    /// `at` (milliseconds since 1970, from `list`) as seen `since` after
    /// `list` came: how old its machine's daemon said it was as it
    /// answered, against that machine's clock and never this device's,
    /// and the time gone by here since.
    pub fn of(at: u64, list: &Worktrees, since: Duration) -> Age {
        Age { short: seen_short(list.age(at) + since), exact: Local::of(at).stamp() }
    }
}

/// A worktree's card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its folder.
    pub path: PathBuf,
    /// Its folder's name.
    pub name: String,
    /// Its branch, or "detached at 3f2a9c1".
    pub head: Said,
    /// Its marks, in the order drawn.
    pub marks: Vec<Mark>,
    /// When git made it, where known, in milliseconds since 1970 on its
    /// machine's clock: said as an [`Age`] where it is drawn
    /// ([`super::listing::Listing::age`]).
    pub made: Option<u64>,
    /// When its last commit was made, the same way.
    pub last_commit: Option<u64>,
    /// Against the default branch: `1 ahead` and `+403 −2 in 6 files`.
    pub against: Option<Against>,
    /// How many changes aren't committed; `None` when it couldn't be read.
    pub uncommitted: Option<u32>,
    /// Why git couldn't read it, in git's words.
    pub unreadable: Option<Said>,
    /// The terminals working there, as the daemon said: each is named
    /// where it is drawn, as the branch switcher names its place ("web ·
    /// studio").
    pub terminals: Vec<TerminalId>,
    /// The disk its folder uses, as far as its daemon has told.
    pub size: DiskSize,
}

impl Line {
    /// It has nothing to lose: its second line says "merged" in place of
    /// its counts.
    pub fn is_merged(&self) -> bool {
        self.marks.contains(&Mark::NothingToLose)
    }
}

/// A worktree against its repository's default branch, as the row says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Against {
    /// The default branch ("main").
    pub base: String,
    /// The counts.
    pub counts: AgainstDefault,
}

impl Against {
    /// "in 6 files", "in 1 file".
    pub fn files(&self) -> Message {
        worktrees::changed_files(self.counts.files_changed.into())
    }

    /// "1 ahead".
    pub fn ahead(&self) -> Message {
        worktrees::ahead(self.counts.ahead.into())
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// A repository: its name and path, heading its worktrees.
    Repository {
        /// Its main checkout's folder, or a bare repository's own.
        path: PathBuf,
        /// The folder's name.
        name: String,
        /// It is bare: it has no main checkout.
        bare: bool,
        /// How many linked worktrees it has.
        worktrees: usize,
        /// The disk they use together: measuring while any of them is,
        /// unknown when any of them is for good.
        size: DiskSize,
    },
    /// A worktree.
    Worktree(Box<Line>),
}

impl Row {
    /// How much of the list's height it takes, the gap under a card
    /// with it.
    pub fn height(&self) -> f32 {
        match self {
            Row::Repository { .. } => REPOSITORY,
            Row::Worktree(_) => CARD + CARD_GAP,
        }
    }

    /// The worktree's row, if it is one.
    pub fn line(&self) -> Option<&Line> {
        match self {
            Row::Worktree(line) => Some(line),
            Row::Repository { .. } => None,
        }
    }
}

/// The rows of `list`, biggest first (repositories by the disk their
/// worktrees use together, worktrees within one by their own; what isn't
/// measured last, and what ties as the daemon listed it): built once
/// when it comes, not each time it is drawn.
pub fn rows(list: &Worktrees) -> Vec<Row> {
    matching_rows(list, &[], |_, _| true)
}

/// Keep the previous full list's relative order, with new entries after
/// existing ones. Only visible folders contribute to a filtered heading.
pub(super) fn matching_rows(
    list: &Worktrees,
    previous: &[Row],
    mut include: impl FnMut(&Repository, &Worktree) -> bool,
) -> Vec<Row> {
    let mut repositories = BTreeMap::new();
    let mut folders = BTreeMap::new();
    for (position, row) in previous.iter().enumerate() {
        match row {
            Row::Repository { path, .. } => repositories.insert(path, position),
            Row::Worktree(line) => folders.insert(&line.path, position),
        };
    }
    let mut groups = Vec::new();
    for repo in &list.repositories {
        let worktrees: Vec<_> = repo.worktrees.iter().filter(|tree| include(repo, tree)).collect();
        if !worktrees.is_empty() {
            let measured = worktrees.iter().filter_map(|tree| tree.size.bytes()).fold(0, u64::saturating_add);
            groups.push((measured, repo, worktrees));
        }
    }
    groups.sort_by_key(|(bytes, repo, _)| {
        (repositories.get(&repo.path).copied().unwrap_or(usize::MAX), std::cmp::Reverse(*bytes))
    });
    let mut out = Vec::new();
    for (bytes, repo, mut worktrees) in groups {
        out.push(heading(repo, &worktrees, bytes));
        worktrees
            .sort_by_key(|w| (folders.get(&w.path).copied().unwrap_or(usize::MAX), std::cmp::Reverse(w.size.bytes())));
        out.extend(worktrees.into_iter().map(|w| Row::Worktree(Box::new(line(w)))));
    }
    out
}

fn heading(repository: &Repository, worktrees: &[&Worktree], bytes: u64) -> Row {
    let any = |size: DiskSize| worktrees.iter().any(|w| w.size == size);
    let size = match (any(DiskSize::Measuring), any(DiskSize::Unknown)) {
        (true, _) => DiskSize::Measuring,
        (false, true) => DiskSize::Unknown,
        (false, false) => DiskSize::Known(bytes),
    };
    Row::Repository {
        path: repository.path.clone(),
        name: folder_name(&repository.path),
        bare: repository.bare,
        worktrees: worktrees.len(),
        size,
    }
}

/// What a repository's heading says at its right: "2 worktrees · 19.3
/// GB", "1 worktree · measuring…".
pub fn heading_words(linked: usize, size: DiskSize) -> Message {
    words::joined(worktrees::count(linked as u64), size_words(size))
}

/// What the list's heading says of `list`, `since` after it came: "3
/// linked worktrees in 2 repositories · searched 3m ago" (an age as a
/// row's, [`Age::of`]), and that the search stopped at one of its bounds.
pub fn summary(list: &Worktrees, since: Duration) -> Message {
    let linked = list.repositories.iter().map(|r| r.worktrees.len() as u64).sum();
    let age = list.age(list.searched_at) + since;
    let searched = if age < Duration::from_secs(60) { words::just_now().into() } else { seen_short(age) };
    let repositories = list.repositories.len() as u64;
    let summary = worktrees::summary(worktrees::linked(linked), worktrees::repositories(repositories), searched);
    if list.cut { words::joined(summary, worktrees::cut()) } else { summary }
}

/// A folder's name, as a row and the dialog say it.
pub fn folder_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn line(w: &Worktree) -> Line {
    let facts = w.facts();
    let marks = [(w.locked, Mark::Locked), (w.gone, Mark::FolderGone), (w.has_nothing_to_lose(), Mark::NothingToLose)];
    let against = facts.and_then(|f| match &f.compared_with {
        ComparedWith::MergeBase { branch, counts, .. } => Some(Against { base: branch.clone(), counts: *counts }),
        ComparedWith::Head | ComparedWith::Nothing => None,
    });
    Line {
        path: w.path.clone(),
        name: folder_name(&w.path),
        head: head_words(&w.head),
        marks: marks.into_iter().filter_map(|(on, mark)| on.then_some(mark)).collect(),
        made: w.made_at,
        last_commit: facts.and_then(|f| f.last_commit_at),
        against,
        uncommitted: facts.map(|f| f.uncommitted),
        unreadable: match &w.state {
            State::Unreadable { reason } => Some(Said::AsSent(reason.clone())),
            State::Read(_) => None,
        },
        terminals: w.terminals.clone(),
        size: w.size,
    }
}

/// A worktree's branch, or "detached at 3f2a9c1".
pub fn head_words(head: &Head) -> Said {
    match head {
        Head::Branch(branch) => Theirs::name(branch).into(),
        Head::Detached(commit) => changes::detached_at(Theirs::id(&commit[..commit.len().min(SHORT_ID)])).into(),
    }
}

#[cfg(test)]
mod tests;
