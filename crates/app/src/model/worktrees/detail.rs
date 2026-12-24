//! The worktree a worktrees tab shows the files of: its
//! tree with the changed files marked, and the selected file, a changed
//! one as its diff against what its machine's daemon compared the
//! worktree with (the changes view's own model, comparing the working
//! tree from the commit the list names: the app finds no base, D27) and
//! an unchanged one as its text, as the file viewer shows it. Read-only:
//! nothing is staged here.

use super::tree::{FileMark, Tree, TreeRow};
use crate::language::Said;
use crate::model::changes::{GitDone, GitJob, List, View as Changes};
use crate::model::layout::TabId;
use crate::model::machines::MachineId;
use crate::model::viewer::Viewer;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use yori_client::files::Listing;
use yori_client::git::diff::{Change, FileDiff};
use yori_client::git::{Compare, FileKind};
use yori_client::worktrees::{State, Worktree};

/// One worktree's files and diffs.
#[derive(Debug, Clone)]
pub struct Detail {
    /// Its folder is gone: there is nothing to list or compare.
    pub gone: bool,
    /// Why git couldn't read it, in git's words, as its list says: its
    /// daemon compared it with nothing, so no diff is read.
    pub unreadable: Option<Said>,
    /// Its changes since what its daemon compared it with, and the diff
    /// shown.
    pub changes: Changes,
    /// Its file tree, which knows the worktree's folder.
    tree: Tree,
    /// A file shown as text in place of a diff: its path from the
    /// worktree, and its text. Its `reading` says a read of it is wanted
    /// or under way (the tab asks for one at a time).
    pub text: Option<(String, Viewer)>,
    /// Each changed file's mark, by its path from the worktree, as of the
    /// last read of the changes.
    marks: BTreeMap<String, FileMark>,
    /// The tree's rows, built when a listing or the changes come or a
    /// folder is opened or closed, not each time they are drawn.
    rows: Vec<TreeRow>,
}

impl Detail {
    /// The files of `worktree` on `machine` (named `machine_name`), in the
    /// tab `tab`, and the folders to list for its tree.
    pub fn new(machine: &MachineId, machine_name: &str, worktree: &Worktree, tab: TabId) -> (Detail, Vec<String>) {
        let changes = Changes::new(machine.clone(), machine_name.to_string(), worktree.path.clone(), tab, None);
        let (tree, asks) = Tree::new(machine.clone(), worktree.path.clone());
        let mut detail = Detail {
            gone: worktree.gone,
            unreadable: None,
            changes,
            tree,
            text: None,
            marks: BTreeMap::new(),
            rows: Vec::new(),
        };
        detail.follow(worktree);
        detail.build_rows();
        (detail, if worktree.gone { Vec::new() } else { asks })
    }

    /// Its list says `worktree` now: its diff starts from what the daemon
    /// compared it with there. Whether that changed, so its changes are
    /// to be read again.
    pub fn follow(&mut self, worktree: &Worktree) -> bool {
        self.unreadable = match &worktree.state {
            State::Unreadable { reason } => Some(Said::AsSent(reason.clone())),
            State::Read(_) => None,
        };
        let Some(facts) = worktree.facts() else { return false };
        let compare = Compare::WorkingTree(facts.compared_with.clone());
        if self.changes.compare == compare {
            return false;
        }
        self.changes.compare = compare;
        true
    }

    /// The read of its changes to make now, if there is something to
    /// compare it with and no read is under way (one wanted meanwhile
    /// follows it).
    pub fn want_changes(&mut self) -> Option<GitJob> {
        if self.gone || self.unreadable.is_some() {
            return None;
        }
        self.changes.want_read()
    }

    /// The worktree's folder.
    pub fn path(&self) -> &Path {
        self.tree.root()
    }

    fn build_rows(&mut self) {
        self.rows = self.tree.rows(&self.marks);
    }

    /// The tree's rows, top to bottom.
    pub fn tree_rows(&self) -> &[TreeRow] {
        &self.rows
    }

    /// How far the tree is scrolled, in rows.
    pub fn tree_scroll(&self) -> usize {
        self.tree.scroll
    }

    /// Scroll the tree by `rows`. Whether it moved.
    pub fn scroll_tree(&mut self, rows: isize) -> bool {
        let most = self.rows.len().saturating_sub(1);
        let next = (self.tree.scroll as isize + rows).clamp(0, most as isize) as usize;
        std::mem::replace(&mut self.tree.scroll, next) != next
    }

    /// Open or close `folder` of the tree: the folders to list.
    pub fn toggle(&mut self, folder: &str) -> Vec<String> {
        let asks = self.tree.toggle(folder);
        self.build_rows();
        asks
    }

    /// Show every row of `folder` of the tree, past the cap.
    pub fn show_all(&mut self, folder: &str) {
        self.tree.show_all(folder);
        self.build_rows();
    }

    /// Every open folder of the tree, to list again.
    pub fn read_tree_again(&mut self) -> Vec<String> {
        self.tree.read_again()
    }

    /// Whether the tree asked for a listing of `folder` that hasn't come.
    pub fn asked(&self, folder: &str) -> bool {
        self.tree.asked(folder)
    }

    /// The listing of `folder` the tree asked for came: the next to list.
    pub fn on_listed(&mut self, folder: &str, result: Result<Listing, crate::model::files::Refusal>) -> Vec<String> {
        let asks = self.tree.on_listed(folder, result);
        self.build_rows();
        asks
    }

    /// Each changed file's mark, by its path from the worktree.
    pub fn marks(&self) -> &BTreeMap<String, FileMark> {
        &self.marks
    }

    /// The marks of the changes as last read.
    fn read_marks(&self) -> BTreeMap<String, FileMark> {
        let status = self.changes.read.as_ref().map(|r| r.status());
        let files = status.into_iter().flat_map(|s| &s.files);
        let untracked: HashSet<&str> = files.filter(|f| f.kind == FileKind::New).map(|f| f.path.as_str()).collect();
        let mark = |f: &FileDiff| match f.change {
            Change::New if untracked.contains(f.path.as_str()) => FileMark::New,
            Change::New | Change::Copied => FileMark::Added,
            Change::Modified => FileMark::Modified,
            Change::Deleted => FileMark::Deleted,
            Change::Renamed => FileMark::Renamed,
        };
        self.changes.files(List::WorkingTree).iter().map(|f| (f.path.clone(), mark(f))).collect()
    }

    /// The file shown, by its path from the worktree.
    pub fn selected(&self) -> Option<&str> {
        match &self.text {
            Some((path, _)) => Some(path),
            None => self.changes.selected.as_ref().map(|(_, path)| path.as_str()),
        }
    }

    /// Whether the changes' read has `path`'s lines to draw as a diff: not
    /// for a new file it lists by name only (past the new files it reads,
    /// or where its output was cut), whose text is shown instead.
    fn has_diff(&self, path: &str) -> bool {
        let file = self.changes.files(List::WorkingTree).iter().find(|f| f.path == path);
        file.is_some_and(|f| f.change != Change::New || f.binary || !f.hunks.is_empty())
    }

    /// Show the file at `path` (from the worktree): a changed one as its
    /// diff, any other as its text, which is then wanted (an unchanged
    /// file, or a new one whose content the changes' read didn't carry).
    pub fn show(&mut self, path: &str) {
        if self.has_diff(path) && self.changes.select(List::WorkingTree, path).is_ok() {
            self.text = None;
            return;
        }
        let file = self.path().join(path).display().to_string();
        let mut viewer = Viewer::new_read_only(self.changes.machine.clone(), file, None);
        viewer.reading = true;
        self.text = Some((path.to_string(), viewer));
    }

    /// The text shown is wanted again if it is small enough to be read
    /// again (as a viewer tab shown again).
    pub fn read_text_again(&mut self) {
        if let Some((_, viewer)) = self.text.as_mut().filter(|(_, viewer)| viewer.rereads()) {
            viewer.reading = true;
        }
    }

    /// What a read of the changes found, or why it failed: taken in, the
    /// marks with it. The read to ask next (one wanted meanwhile), and
    /// the folders to list.
    pub fn take_changes(&mut self, result: Result<GitDone, Said>) -> (Option<GitJob>, Vec<String>) {
        let result = result.and_then(|done| match done {
            GitDone::Changes(read) => Ok(read),
            other => Err(other.unexpected()),
        });
        let next = self.changes.on_read(result);
        (next, self.on_changes_read())
    }

    /// The changes were read: the marks are theirs now, and each folder
    /// holding one opens, once. The folders to list. The file the read
    /// shows at once is shown as a click would show it: a new one it
    /// lists by name only as its text, which is then wanted.
    fn on_changes_read(&mut self) -> Vec<String> {
        self.marks = self.read_marks();
        let first = self.changes.selected.as_ref().map(|(_, path)| path.clone());
        if let Some(path) = first.filter(|path| self.text.is_none() && !self.has_diff(path)) {
            self.show(&path);
        }
        let asks = self.tree.open_changed(self.marks.keys().map(String::as_str));
        self.build_rows();
        asks
    }
}

#[cfg(test)]
mod tests {
    use super::super::listing::tests::worktree;
    use super::*;
    use yori_client::git::diff::{Hunk, Line, LineKind};
    use yori_client::git::{Changes as Read, ChangesRead, File, Status};

    fn file(path: &str, change: Change, lines: &[&str]) -> FileDiff {
        let lines: Vec<Line> = lines
            .iter()
            .map(|l| Line { kind: LineKind::Added, text: l.to_string(), no_newline: false, raw: None })
            .collect();
        let hunk =
            Hunk { old_start: 0, old_len: 0, new_start: 1, new_len: lines.len() as u32, section: String::new(), lines };
        let hunks = if hunk.lines.is_empty() { Vec::new() } else { vec![hunk] };
        FileDiff {
            path: path.into(),
            from: None,
            change,
            old_id: None,
            new_id: None,
            mode: None,
            binary: false,
            hunks,
            whole: true,
        }
    }

    /// `/h/links` shown, its changes read as `branch`, the `untracked` not tracked.
    fn read(branch: Vec<FileDiff>, untracked: &[&str]) -> Detail {
        let (mut detail, _) = Detail::new(&MachineId::new("s"), "studio", &worktree("/h/links", "links"), TabId(1));
        take(&mut detail, branch, untracked);
        detail
    }

    fn take(detail: &mut Detail, branch: Vec<FileDiff>, untracked: &[&str]) {
        let new = |path: &&str| File {
            path: path.to_string(),
            from: None,
            staged: '.',
            unstaged: '.',
            kind: FileKind::New,
            index: None,
        };
        let status =
            Status { root: "/h/links".into(), files: untracked.iter().map(new).collect(), ..Status::default() };
        let mut changes = Read::default();
        *changes.status_mut() = status;
        *changes.compare_mut() = detail.changes.compare.clone();
        *changes.branch_mut() = branch;
        detail.changes.want_read();
        detail.changes.on_read(Ok(ChangesRead::Repository(Box::new(changes))));
    }

    #[test]
    fn marks_are_the_changes_as_read_worked_out_once_when_they_come() {
        let changed = vec![
            file("src/links.rs", Change::New, &["a"]),
            file("README.md", Change::Modified, &["b"]),
            file("old.txt", Change::Deleted, &[]),
            file("notes.txt", Change::New, &["c"]),
        ];
        let mut detail = read(changed, &["notes.txt"]);
        assert!(detail.marks().is_empty(), "not until the read is taken in");
        detail.on_changes_read();
        let marks: Vec<(&str, &str)> = detail.marks().iter().map(|(p, m)| (p.as_str(), m.letter())).collect();
        assert_eq!(marks, [("README.md", "M"), ("notes.txt", "new"), ("old.txt", "D"), ("src/links.rs", "A")]);
        // A later read's marks show once it has been taken in, not before:
        // drawing and scrolling in between work nothing out again.
        take(&mut detail, vec![file("README.md", Change::Modified, &["b"])], &[]);
        assert_eq!(detail.marks().len(), 4);
        detail.on_changes_read();
        assert_eq!(detail.marks().len(), 1);
    }

    #[test]
    fn a_new_file_the_read_lists_by_name_only_is_shown_as_its_text() {
        // Past the new files whose content a read carries, one is listed
        // with no lines: its diff would be empty.
        let changed = vec![file("first.txt", Change::New, &["in full"]), file("past.txt", Change::New, &[])];
        let mut detail = read(changed, &["first.txt", "past.txt"]);
        detail.on_changes_read();
        detail.show("first.txt");
        assert!(detail.text.is_none(), "its diff");
        detail.show("past.txt");
        let (path, viewer) = detail.text.as_ref().unwrap();
        assert_eq!((path.as_str(), viewer.path.as_str(), viewer.reading), ("past.txt", "/h/links/past.txt", true));
        assert_eq!(detail.selected(), Some("past.txt"));
        // An unchanged file, as before; a changed one takes the text's place.
        detail.show("src/main.rs");
        assert_eq!(detail.selected(), Some("src/main.rs"));
        detail.show("first.txt");
        assert!(detail.text.is_none());
    }

    #[test]
    fn a_name_only_new_file_shown_first_when_the_changes_come_is_its_text_too() {
        // The only change is a new file the read lists by name: it is the
        // file shown at once, as its text, never as an empty diff.
        let mut detail = read(vec![file("past.txt", Change::New, &[])], &["past.txt"]);
        detail.on_changes_read();
        let shown = detail.text.as_ref().map(|(path, viewer)| (path.as_str(), viewer.reading));
        assert_eq!(shown, Some(("past.txt", true)), "its text, to be read");
        // A file the person chose since stays when the changes are read again.
        detail.show("src/main.rs");
        take(&mut detail, vec![file("past.txt", Change::New, &[])], &["past.txt"]);
        detail.on_changes_read();
        assert_eq!(detail.selected(), Some("src/main.rs"));
    }
}
