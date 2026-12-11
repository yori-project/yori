//! The changes view:
//! one repository's changes, in a tab of its own in the session group of
//! the pane it was opened from, this device's own (never in a structure). On
//! the left the branch button with ahead and behind, Uncommitted or Branch vs
//! main, the staged and not-staged files with their checkboxes, and the commit
//! message and button; on the right the selected file's diff, unified or side
//! by side, with Stage file, Stage hunk, word highlights and folded unchanged
//! lines.
//!
//! The model runs nothing: what to read or change goes out as a
//! [`GitJob`], one read at a time and the changes one after another, each
//! an exec on the repository's machine, and what came back comes in
//! through [`View::on_read`] and [`View::on_written`]. Nothing is ever
//! staged but the file or hunk a person picked.

mod against;
mod binary;
mod folds;
mod git_job;
mod rows;
mod selection;
mod shown_diff;
pub mod sides;
pub mod syntax;
mod words;
mod writes;

use super::layout::TabId;
use super::machines::{MachineId, Place};
use binary::sizes_asked;
pub use git_job::{GitDone, GitJob};
use rows::RowsKey;
pub use rows::{Cell, Row, Span};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
pub use writes::Said;
use yori_client::git::diff::FileDiff;
use yori_client::git::{Changes, ChangesRead, Compare, Write};

/// A file with more changed lines than this is folded until opened.
pub const BIG_FILE: u64 = 2_000;

/// Which list a file is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum List {
    /// Staged against `HEAD`.
    Staged,
    /// Not staged, against the index (new files too).
    Unstaged,
    /// The branch against its merge base (Branch vs main).
    Branch,
    /// Unmerged files, above Staged while there are any.
    Conflicts,
    /// The working tree against its merge base, new files too (a
    /// worktrees tab's).
    WorkingTree,
}

impl List {
    /// Whether nothing of it is staged or unstaged from the view: what a
    /// branch committed, and a worktrees tab's list.
    pub fn read_only(self) -> bool {
        matches!(self, List::Branch | List::WorkingTree)
    }
}

/// How a diff is laid out: unified by default, remembered on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "&'static str")]
pub enum DiffLayout {
    /// One column, removed lines above added ones.
    #[default]
    Unified,
    /// The old side on the left, the new on the right.
    SideBySide,
}

impl DiffLayout {
    /// How `layout.json` and `state` say it.
    pub fn word(self) -> &'static str {
        match self {
            DiffLayout::Unified => "unified",
            DiffLayout::SideBySide => "side-by-side",
        }
    }

    /// The layout `word` names.
    pub fn from_word(word: &str) -> Option<DiffLayout> {
        match word {
            "unified" => Some(DiffLayout::Unified),
            "side-by-side" => Some(DiffLayout::SideBySide),
            _ => None,
        }
    }
}

/// Read from its word in `layout.json`: a word this build doesn't know
/// isn't one, and is kept as it was.
impl TryFrom<String> for DiffLayout {
    type Error = String;

    fn try_from(word: String) -> Result<DiffLayout, String> {
        DiffLayout::from_word(&word).ok_or(word)
    }
}

/// Written as its word.
impl From<DiffLayout> for &'static str {
    fn from(value: DiffLayout) -> &'static str {
        value.word()
    }
}

/// Something in a changes view that can be clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// The branch button: opens the branch switcher.
    Branch,
    /// Uncommitted or Branch vs main.
    Compare(Compare),
    /// A file's row: shows it.
    File(List, String),
    /// A file's checkbox: stages it (not staged) or unstages it (staged).
    Check(List, String),
    /// The commit message field.
    Message,
    /// The commit button.
    Commit,
    /// Unified or Side by side.
    Layout(DiffLayout),
    /// Stage file (or Unstage file, in the staged list).
    StageFile,
    /// Stage hunk (or Unstage hunk) on hunk `n` (from 0).
    StageHunk(usize),
    /// A fold: shows the unchanged lines before hunk `n`.
    Fold(usize),
    /// "Show" on a big file.
    Open,
    /// The diff itself (scrolls; focuses the view).
    Diff,
    /// The file list itself.
    Files,
    /// The sync button, the "⋯" button, the field under the header and
    /// "Run in a terminal".
    Actions(super::git_actions::Hit),
}

/// One changes view.
#[derive(Debug, Clone)]
pub struct View {
    /// The repository's machine.
    pub machine: MachineId,
    /// The folder it was opened in.
    pub folder: PathBuf,
    /// Its tab.
    pub tab: TabId,
    /// The session whose group it sits in, if it's still there.
    pub place: Option<Place>,
    /// The repository's name, for its tab ("api · changes").
    pub name: String,
    /// The machine's name, for "git isn't installed on build".
    pub machine_name: String,
    /// What it compares.
    pub compare: Compare,
    /// The last read that worked.
    pub read: Option<Changes>,
    /// A read is running.
    pub reading: bool,
    /// Another was asked for meanwhile.
    pub again: bool,
    /// Why there's nothing to show: no git, not a repository, a read that failed.
    pub problem: Option<String>,
    /// The machine has no git.
    pub no_git: bool,
    /// The file shown, by list and path.
    pub selected: Option<(List, String)>,
    /// The hunk the keys act on, in the file shown.
    pub hunk: usize,
    /// How far the diff is scrolled, in rows.
    pub scroll: usize,
    /// How far the file list is scrolled, in rows.
    pub list_scroll: usize,
    /// Files over [`BIG_FILE`] lines opened anyway.
    pub opened: BTreeSet<(List, String)>,
    /// Folds expanded: a file's, before its hunk.
    pub expanded: BTreeSet<(List, String, usize)>,
    /// Blobs read for folded lines, by id: their lines, and whether cut.
    pub blobs: HashMap<String, (Vec<String>, bool)>,
    /// Blobs being read.
    pub blobs_asked: BTreeSet<String>,
    /// The sides of files shown, highlighted.
    pub syntax: syntax::Syntax,
    /// Binary files' sizes, by list and path.
    pub sizes: HashMap<(List, String), (Option<u64>, Option<u64>)>,
    /// The commit message being written.
    pub message: String,
    /// The message field has the keyboard.
    pub editing: bool,
    /// Changes waiting their turn, oldest first.
    pub writes: VecDeque<Write>,
    /// The change running.
    pub writing: Option<Write>,
    /// What the last change said.
    pub said: Option<Said>,
    /// Changes done so far, for [`View::hunk_write`]: a hunk's patch is
    /// checked against blob ids, which only a read after the last change has.
    pub written: u64,
    /// [`View::written`] when the read running was asked for.
    pub read_from: u64,
    /// [`View::written`] when the read shown was asked for.
    pub read_of: u64,
    /// Bumped as a read or a blob comes in: what [`View::rows`]' cache
    /// can't see in its key.
    pub version: u64,
    /// The file shown's rows, as last built, and what they were built from.
    rows_cache: RefCell<Option<(RowsKey, Rc<[Row]>)>>,
    /// It is shown, as of the last turn: a view shown again is read again.
    pub shown: bool,
    /// The git menu's side of it.
    pub actions: super::git_actions::Actions,
}

impl View {
    /// A view of the repository `folder` is in on `machine`, not read yet.
    pub fn new(machine: MachineId, machine_name: String, folder: PathBuf, tab: TabId, place: Option<Place>) -> View {
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into());
        View {
            machine,
            folder,
            tab,
            place,
            name,
            machine_name,
            compare: Compare::Uncommitted,
            read: None,
            reading: false,
            again: false,
            problem: None,
            no_git: false,
            selected: None,
            hunk: 0,
            scroll: 0,
            list_scroll: 0,
            opened: BTreeSet::new(),
            expanded: BTreeSet::new(),
            blobs: HashMap::new(),
            blobs_asked: BTreeSet::new(),
            syntax: syntax::Syntax::default(),
            sizes: HashMap::new(),
            message: String::new(),
            editing: false,
            writes: VecDeque::new(),
            writing: None,
            said: None,
            written: 0,
            read_from: 0,
            read_of: 0,
            version: 0,
            rows_cache: RefCell::new(None),
            shown: false,
            actions: Default::default(),
        }
    }

    /// The same view, comparing `compare` from its first read.
    pub fn comparing(mut self, compare: Compare) -> View {
        self.compare = compare;
        self
    }

    /// Its tab's title: "api · changes".
    pub fn title(&self) -> String {
        format!("{} · changes", self.name)
    }

    /// The repository's top folder, once read.
    pub fn root(&self) -> Option<&PathBuf> {
        self.read.as_ref().map(|r| &r.status.root)
    }

    /// Read again: the job, or `None` while one runs (it follows).
    pub fn want_read(&mut self) -> Option<GitJob> {
        if self.reading {
            self.again = true;
            return None;
        }
        self.reading = true;
        self.read_from = self.written;
        Some(GitJob::Changes { folder: self.folder.clone(), compare: self.compare.clone() })
    }

    /// A read came back. What to ask next: a read asked for meanwhile.
    pub fn on_read(&mut self, result: Result<ChangesRead, String>) -> Option<GitJob> {
        self.reading = false;
        match result {
            Ok(ChangesRead::Repository(c)) => {
                // A read of the other comparison, asked before a toggle: dropped.
                if c.compare == self.compare {
                    if let Some(root) = c.status.root.file_name() {
                        self.name = root.to_string_lossy().into_owned();
                    }
                    self.read = Some(*c);
                    self.version += 1;
                    self.read_of = self.read_from;
                    self.problem = None;
                    self.no_git = false;
                    self.keep_selection();
                } else {
                    self.again = true;
                }
            }
            Ok(ChangesRead::NotARepository) => {
                self.read = None;
                self.problem = Some("this folder isn't in a repository".into());
            }
            Ok(ChangesRead::NoGit) => {
                self.read = None;
                self.no_git = true;
                self.problem = Some(format!("git isn't installed on {}", self.machine_name));
            }
            // What showed stays; why is said.
            Err(why) => self.problem = Some(format!("couldn't read the changes: {why}")),
        }
        if std::mem::take(&mut self.again) { self.want_read() } else { None }
    }

    /// The files of `list` in the last read.
    pub fn files(&self, list: List) -> &[FileDiff] {
        let Some(r) = &self.read else { return &[] };
        match list {
            List::Staged => &r.staged,
            List::Unstaged => &r.unstaged,
            // A read of the working tree lists it where a branch's would be.
            List::Branch | List::WorkingTree => &r.branch,
            List::Conflicts => &r.conflicts,
        }
    }

    /// The lists shown, in order.
    pub fn lists(&self) -> &'static [List] {
        match self.compare {
            Compare::Uncommitted if !self.files(List::Conflicts).is_empty() => {
                &[List::Conflicts, List::Staged, List::Unstaged]
            }
            Compare::Uncommitted => &[List::Staged, List::Unstaged],
            Compare::Branch => &[List::Branch],
            Compare::WorkingTree(_) => &[List::WorkingTree],
        }
    }

    /// Every file listed, in order: `(list, its place in it)`.
    pub fn entries(&self) -> Vec<(List, usize)> {
        self.lists().iter().flat_map(|l| (0..self.files(*l).len()).map(move |i| (*l, i))).collect()
    }

    /// The file shown.
    pub fn file(&self) -> Option<(List, &FileDiff)> {
        let (list, path) = self.selected.as_ref()?;
        self.files(*list).iter().find(|f| &f.path == path).map(|f| (*list, f))
    }

    /// The files staged, as the commit button counts them.
    pub fn staged_count(&self) -> usize {
        self.read.as_ref().map(|r| r.staged.len()).unwrap_or(0)
    }

    /// "Commit 1 staged file", or what stops a commit.
    pub fn commit_label(&self) -> String {
        let conflicts = self.files(List::Conflicts).len();
        if conflicts > 0 {
            return format!("Resolve {} first", super::git_menu::conflicts(conflicts));
        }
        match self.staged_count() {
            0 => "Nothing staged".into(),
            1 => "Commit 1 staged file".into(),
            n => format!("Commit {n} staged files"),
        }
    }
}

#[cfg(test)]
mod tests;
