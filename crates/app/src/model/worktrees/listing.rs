//! One machine's worktrees as its daemon last listed them, for its tab
//! and the icon on its sidebar row: asked one at a time,
//! an ask made while one runs following it. A list with sizes still
//! being measured comes once more by itself when its daemon is done:
//! nothing is asked for that, and nothing here waits a set time (D27).

use super::candidate::Candidate;
use super::rows::{Age, Row, matching_rows, rows, summary};
use crate::language::{Message, Said};
use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;
use yori_client::worktrees::{Repository, Worktree, Worktrees};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Sidebar,
    Measuring,
    Fixed,
}

/// A machine's list, and the ask under way.
#[derive(Debug, Clone, Default)]
pub struct Listing {
    /// The last list that came.
    pub list: Option<Worktrees>,
    /// When it came: its ages are the daemon's as it answered, and the
    /// time gone by since.
    came: Option<Instant>,
    /// An ask is under way.
    pub reading: bool,
    /// Another was wanted meanwhile.
    again: bool,
    /// Why the last ask failed; what was listed before stays.
    pub problem: Option<Said>,
    /// The rows of `list`, built when it came.
    rows: Vec<Row>,
    ready_rows: Vec<Row>,
    order: Order,
    pub(crate) candidates: BTreeMap<PathBuf, Candidate>,
    pub(crate) ready_count: usize,
    /// How many asks have been answered.
    pub reads: u64,
    /// How many asks have been made: they are answered one at a time, in
    /// order, so the answer that makes `reads` a number is that ask's.
    asked: u64,
    /// How many lists came again by themselves with sizes measured since.
    pub measured: u64,
}

impl Listing {
    /// Ask again: whether to ask now (`false` while one runs: it follows).
    pub fn want_read(&mut self) -> bool {
        if self.reading {
            self.again = true;
            return false;
        }
        self.reading = true;
        self.asked += 1;
        true
    }

    /// The first answer that an ask wanted from now on gets: what `reads`
    /// is once a list no older than now has come. An ask under way was
    /// made before now, and the one wanted now follows it.
    pub fn fresh_from(&self) -> u64 {
        self.asked + 1
    }

    /// Whether the last answer was to an ask made at or after the moment
    /// [`Listing::fresh_from`] gave `from`.
    pub fn is_fresh(&self, from: u64) -> bool {
        self.reads >= from
    }

    /// An ask was answered, at `now`. Whether to ask again, for one
    /// wanted meanwhile.
    pub fn on_read(&mut self, result: Result<Worktrees, Said>, now: Instant) -> bool {
        self.reading = false;
        self.reads += 1;
        match result {
            Ok(list) => {
                self.replace(list, now);
                self.problem = None;
            }
            Err(why) => self.problem = Some(why),
        }
        std::mem::take(&mut self.again) && self.want_read()
    }

    /// A list its daemon sent once more by itself came at `now`, with
    /// the sizes it has measured since. It is taken, whole, only when it
    /// is the list held come again: a later ask may have been answered
    /// meanwhile, and another ask's list says nothing of this one's
    /// worktrees, whatever their paths.
    pub fn on_measured(&mut self, measured: Worktrees, now: Instant) {
        if !self.list.as_ref().is_some_and(|held| measured.is_again(held)) {
            return;
        }
        self.measured += 1;
        self.replace(measured, now);
    }

    fn replace(&mut self, list: Worktrees, now: Instant) {
        self.list = Some(list);
        self.came = Some(now);
        self.rebuild();
    }

    pub(crate) fn open_tab(&mut self) {
        self.order = Order::Measuring;
        self.rebuild();
    }

    pub(crate) fn close_tab(&mut self) {
        self.order = Order::Sidebar;
    }

    fn rebuild(&mut self) {
        let Some(list) = &self.list else { return };
        self.rows = match self.order {
            Order::Fixed => matching_rows(list, &self.rows, |_, _| true),
            Order::Sidebar | Order::Measuring => rows(list),
        };
        if self.order == Order::Measuring && !self.rows.is_empty() && !list.is_measuring() {
            self.order = Order::Fixed;
        }
        self.candidates.clear();
        self.ready_count = 0;
        self.ready_rows = matching_rows(list, &self.rows, |repo, tree| {
            let candidate = Candidate::from_worktree(&repo.path, tree);
            let ready = candidate.ready();
            self.ready_count += usize::from(ready);
            self.candidates.insert(tree.path.clone(), candidate);
            ready
        });
    }

    /// `at` (a time from the list, in milliseconds since 1970) as seen
    /// at `now`: how old the daemon said it was when it answered, and the
    /// time since the list came, measured here. No clock of this device
    /// is compared with the machine's, and an age still moves between
    /// lists.
    pub fn age(&self, at: u64, now: Instant) -> Option<Age> {
        let (list, came) = (self.list.as_ref()?, self.came?);
        Some(Age::of(at, list, now.saturating_duration_since(came)))
    }

    /// What the list's heading says at `now`, once a list has come.
    pub fn summary(&self, now: Instant) -> Option<Message> {
        let (list, came) = (self.list.as_ref()?, self.came?);
        Some(summary(list, now.saturating_duration_since(came)))
    }

    /// The list's rows, as its tab draws them: none before the first list.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub(crate) fn is_ready(&self, path: &Path) -> bool {
        self.candidates.get(path).is_some_and(Candidate::ready)
    }

    /// Ready rows include only their own groups and size totals.
    pub(crate) fn ready_rows(&self) -> &[Row] {
        &self.ready_rows
    }

    /// Its repositories, none before the first list.
    pub fn repositories(&self) -> &[Repository] {
        self.list.as_ref().map_or(&[], |l| &l.repositories)
    }

    /// How many linked worktrees it lists: the count beside the icon on
    /// its machine's sidebar row.
    pub fn linked(&self) -> usize {
        self.repositories().iter().map(|r| r.worktrees.len()).sum()
    }

    /// The worktree at `path`, with its repository.
    pub fn find(&self, path: &Path) -> Option<(&Repository, &Worktree)> {
        self.repositories().iter().find_map(|r| Some((r, r.worktrees.iter().find(|w| w.path == path)?)))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::language::InEnglish as _;
    use std::path::PathBuf;
    use yori_client::worktrees::{AgainstDefault, ComparedWith, DiskSize, Facts, Generation, Head, State};

    /// A worktree at `path` on `branch`, read, with nothing changed and
    /// not measured yet.
    pub(crate) fn worktree(path: &str, branch: &str) -> Worktree {
        let against = AgainstDefault { ahead: 0, behind: 0, files_changed: 0, insertions: 0, deletions: 0 };
        Worktree {
            path: PathBuf::from(path),
            head: Head::Branch(branch.into()),
            locked: false,
            gone: false,
            made_at: None,
            state: State::Read(Facts {
                last_commit_at: Some(0),
                compared_with: ComparedWith::MergeBase { branch: "main".into(), commit: BASE.into(), counts: against },
                uncommitted: 0,
            }),
            terminals: Vec::new(),
            size: DiskSize::Measuring,
        }
    }

    /// A repository at `path` with `worktrees`, compared with `main`.
    pub(crate) fn repository(path: &str, worktrees: Vec<Worktree>) -> Repository {
        Repository { path: PathBuf::from(path), bare: false, default_branch: Some("main".into()), worktrees }
    }

    /// The merge base every [`worktree`] here is compared with.
    pub(crate) const BASE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

    /// A list of `repositories`, the daemon's first.
    pub(crate) fn listed(repositories: Vec<Repository>) -> Worktrees {
        listed_at(1, repositories)
    }

    /// A list of `repositories` at `generation` among the daemon's lists
    /// and removals.
    pub(crate) fn listed_at(generation: u64, repositories: Vec<Repository>) -> Worktrees {
        Worktrees { searched_at: 0, cut: false, now: 0, generation: Generation::new(generation), repositories }
    }

    #[test]
    fn one_ask_runs_at_a_time_and_one_wanted_meanwhile_follows() {
        let mut l = Listing::default();
        assert!(l.want_read());
        assert!(!l.want_read(), "one is under way");
        assert!(l.on_read(Ok(listed(Vec::new())), Instant::now()), "the one wanted meanwhile is asked now");
        assert!(l.reading);
        assert!(!l.on_read(Err("the machine didn't answer".into()), Instant::now()));
        assert!(!l.reading && l.list.is_some(), "what was listed stays");
        assert_eq!(l.problem.as_ref().in_english().as_deref(), Some("the machine didn't answer"));
        // Fresh: an answer to an ask made no earlier than it was wanted.
        let from = l.fresh_from();
        assert!(!l.is_fresh(from) && l.want_read());
        let later = l.fresh_from();
        l.want_read();
        assert!(l.on_read(Ok(listed(Vec::new())), Instant::now()), "the one wanted while it ran follows");
        assert!(l.is_fresh(from) && !l.is_fresh(later), "asked before it was wanted: not fresh for that");
        l.on_read(Ok(listed(Vec::new())), Instant::now());
        assert!(l.is_fresh(later));
    }

    #[test]
    fn every_worktree_listed_is_counted_and_found_with_its_repository() {
        let mut l = Listing::default();
        let api = repository("/h/api", vec![worktree("/h/fix", "fix"), worktree("/h/links", "feat/links")]);
        let web = repository("/h/web", vec![worktree("/h/site", "site")]);
        l.want_read();
        l.on_read(Ok(listed(vec![api, web])), Instant::now());
        assert_eq!(l.linked(), 3);
        assert_eq!(l.find(Path::new("/h/fix")).map(|(r, _)| r.path.as_path()), Some(Path::new("/h/api")));
        assert!(l.find(Path::new("/h/api")).is_none(), "a repository's own folder is no worktree");
    }

    #[test]
    fn a_list_come_again_is_taken_only_for_the_list_held_and_another_asks_is_dropped() {
        use DiskSize::{Known, Measuring, Unknown};
        let sized = |path: &str, branch: &str, size| Worktree { size, ..worktree(path, branch) };
        let api = |trees: Vec<Worktree>| vec![repository("/h/api", trees)];
        let sizes = |l: &Listing| {
            let lines = l.rows().iter().filter_map(Row::line);
            lines.map(|line| (line.name.clone(), line.head.in_english(), line.size)).collect::<Vec<_>>()
        };
        let mut l = Listing::default();
        l.want_read();
        let first = vec![sized("/h/typo", "typo", Measuring), sized("/h/links", "links", Measuring)];
        l.on_read(Ok(listed_at(1, api(first))), Instant::now());
        // Asked again meanwhile: another worktree is at `/h/typo` now.
        l.want_read();
        let later = vec![sized("/h/typo", "made-again", Measuring), sized("/h/links", "links", Known(7))];
        l.on_read(Ok(listed_at(2, api(later))), Instant::now());
        let (held, reads) = (sizes(&l), l.reads);
        // The first ask's list comes again, late: it isn't the list held,
        // and its `/h/typo` is another worktree. Nothing is taken from it.
        let of_the_first = vec![sized("/h/typo", "typo", Known(104_000_000)), sized("/h/links", "links", Known(9))];
        l.on_measured(listed_at(1, api(of_the_first)), Instant::now());
        assert_eq!((sizes(&l), l.measured), (held, 0));
        // Only the held list can supply its final measurements.
        let of_the_held = vec![sized("/h/typo", "made-again", Unknown), sized("/h/links", "links", Known(7))];
        l.on_measured(listed_at(2, api(of_the_held)), Instant::now());
        let settled = [("links", "links", Known(7)), ("typo", "made-again", Unknown)];
        assert_eq!(sizes(&l), settled.map(|(name, head, size)| (name.into(), head.into(), size)));
        assert_eq!((l.measured, l.reads, l.reading), (1, reads, false), "it answers no ask");
        // With no list held, there is nothing to take it for.
        let mut empty = Listing::default();
        empty.on_measured(listed(Vec::new()), Instant::now());
        assert!(empty.list.is_none() && empty.rows().is_empty());
    }

    #[test]
    fn an_age_is_the_daemons_as_it_answered_and_the_time_since_the_list_came() {
        use std::time::Duration;
        const HOUR: u64 = 3_600_000;
        let mut l = Listing::default();
        let came = Instant::now();
        assert!(l.age(0, came).is_none() && l.summary(came).is_none(), "no list yet");
        // The machine's clock is far from any this device could have:
        // only its own "now" and the time measured here count.
        let mut list = listed(Vec::new());
        list.now = 10 * HOUR;
        list.searched_at = 10 * HOUR - 180_000;
        l.want_read();
        l.on_read(Ok(list), came);
        let short = |l: &Listing, later: u64| l.age(8 * HOUR, came + Duration::from_millis(later)).unwrap().short;
        assert_eq!(short(&l, 0).in_english(), "2h ago");
        assert_eq!(short(&l, HOUR).in_english(), "3h ago", "an hour on, with no new list");
        assert!(l.summary(came).unwrap().in_english().ends_with("searched 3m ago"));
        assert!(l.summary(came + Duration::from_secs(120)).unwrap().in_english().ends_with("searched 5m ago"));
        // An ask that failed keeps the list and when it came.
        l.want_read();
        l.on_read(Err("the machine didn't answer".into()), came + Duration::from_millis(HOUR));
        assert_eq!(short(&l, HOUR).in_english(), "3h ago");
    }
}
