//! The selected worktree's file tree: the sidebar's folder
//! tree ([`Files`]: lazy listings by the machine's daemon, four in flight
//! at most), starting at the worktree, with the changed files marked and
//! each folder holding changes open, with their count. A file the diff
//! says was deleted is drawn where it was, though no listing has it.

use crate::language::Said;
use crate::model::files::{Files, Purpose, Refusal, Top};
use crate::model::folder_rows::{Shows, Walked, walk};
use crate::model::machines::MachineId;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use yori_client::files::Listing;

/// Git's own folder (a file, in a linked worktree): never listed.
const GIT: &str = ".git";

/// How a changed file is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileMark {
    /// Added since the merge base.
    Added,
    /// Its content changed.
    Modified,
    /// Deleted.
    Deleted,
    /// Renamed, perhaps changed too.
    Renamed,
    /// Not tracked.
    New,
}

impl FileMark {
    /// The mark as drawn: git's letter, or "new".
    pub fn letter(self) -> &'static str {
        match self {
            FileMark::Added => "A",
            FileMark::Modified => "M",
            FileMark::Deleted => "D",
            FileMark::Renamed => "R",
            FileMark::New => "new",
        }
    }
}

/// One row of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeRow {
    /// A folder or a file.
    Entry {
        /// Its path from the worktree.
        path: String,
        /// Its name.
        name: String,
        /// It is a folder.
        folder: bool,
        /// A folder drawn open.
        expanded: bool,
        /// How deep it is (0: in the worktree's own folder).
        depth: usize,
        /// A changed file's mark; a folder's, when the folder itself is
        /// the change (a submodule at another commit).
        mark: Option<FileMark>,
        /// How many changed files a folder holds.
        changed: usize,
    },
    /// "N more" after a folder's first rows: a click shows them all.
    More {
        /// The folder, from the worktree.
        folder: String,
        /// How many aren't drawn.
        hidden: usize,
        /// How deep its rows are.
        depth: usize,
    },
    /// What a folder says in place of its entries: "reading…", why it
    /// couldn't be listed, "empty".
    Note {
        /// The words.
        text: Said,
        /// How deep.
        depth: usize,
    },
}

/// A worktree's tree.
#[derive(Debug, Clone)]
pub struct Tree {
    machine: MachineId,
    root: PathBuf,
    files: Files,
    /// The listings asked for and not answered, by the folder as asked.
    asked: Vec<String>,
    /// Folders opened for the changes they hold: one closed since stays
    /// closed when the changes are read again.
    opened: BTreeSet<String>,
    /// How far it is scrolled, in rows.
    pub scroll: usize,
}

impl Tree {
    /// The tree of the worktree at `root` on `machine`, and the folders
    /// to list for it.
    pub fn new(machine: MachineId, root: PathBuf) -> (Tree, Vec<String>) {
        let mut tree =
            Tree { machine, root, files: Files::default(), asked: Vec::new(), opened: BTreeSet::new(), scroll: 0 };
        let ask = tree.files.toggle(&tree.machine, Top::Home, "").map(|a| a.path);
        let asks = tree.asking(ask);
        (tree, asks)
    }

    /// `folder` (from the worktree) as its machine is asked for it.
    fn absolute(&self, folder: &str) -> String {
        if folder.is_empty() { self.root.display().to_string() } else { self.root.join(folder).display().to_string() }
    }

    fn asking(&mut self, folders: impl IntoIterator<Item = String>) -> Vec<String> {
        let asks: Vec<String> = folders.into_iter().map(|f| self.absolute(&f)).collect();
        self.asked.extend(asks.iter().cloned());
        asks
    }

    /// Open or close `folder`: the folder to list, if any.
    pub fn toggle(&mut self, folder: &str) -> Vec<String> {
        let ask = self.files.toggle(&self.machine, Top::Home, folder).map(|a| a.path);
        self.asking(ask)
    }

    /// Open each folder holding one of `changed` (paths from the
    /// worktree), once: the folders to list.
    pub fn open_changed<'a>(&mut self, changed: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut asks = Vec::new();
        for path in changed {
            let mut folder = Path::new(path).parent();
            let mut chain = Vec::new();
            while let Some(f) = folder.filter(|f| !f.as_os_str().is_empty()) {
                chain.push(f.display().to_string());
                folder = f.parent();
            }
            // Outermost first, so each is listed under an open parent.
            for f in chain.into_iter().rev() {
                if self.opened.insert(f.clone()) && !self.files.tree(&self.machine).is_expanded(Top::Home, &f) {
                    asks.extend(self.files.toggle(&self.machine, Top::Home, &f).map(|a| a.path));
                }
            }
        }
        self.asking(asks)
    }

    /// Every open folder, to list again (the tab shown again, the
    /// window's focus).
    pub fn read_again(&mut self) -> Vec<String> {
        let folders = self.files.to_read_again(&self.machine, "", None);
        let asks: Vec<String> =
            folders.iter().filter_map(|f| self.files.list(&self.machine, f, Purpose::Drawn)).map(|a| a.path).collect();
        self.asking(asks)
    }

    /// The worktree's folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether this tree asked for a listing of `folder` (as asked) that
    /// hasn't come yet.
    pub fn asked(&self, folder: &str) -> bool {
        self.asked.iter().any(|a| a == folder)
    }

    /// The listing of `folder` this tree [`Tree::asked`] for came: the
    /// next folder to list.
    pub fn on_listed(&mut self, folder: &str, result: Result<Listing, Refusal>) -> Vec<String> {
        self.asked.retain({
            let mut taken = false;
            move |a| a != folder || std::mem::replace(&mut taken, true)
        });
        let Ok(from_root) = Path::new(folder).strip_prefix(&self.root) else { return Vec::new() };
        let next = self.files.listed(&self.machine, &from_root.display().to_string(), result).map(|a| a.path);
        self.asking(next)
    }

    /// Show every row of `folder`, past the cap ("N more" clicked).
    pub fn show_all(&mut self, folder: &str) {
        self.files.tree(&self.machine).all_rows.insert(folder.to_string());
    }

    /// Its rows, top to bottom, `marks` the changed files by path: the
    /// sidebar's folder tree walked as the sidebar walks it, each entry
    /// with its mark or the changes it holds, and what the changes name
    /// that no listing has drawn where it was.
    pub fn rows(&self, marks: &BTreeMap<String, FileMark>) -> Vec<TreeRow> {
        let mut out = Vec::new();
        let Some(tree) = self.files.trees.get(&self.machine) else { return out };
        walk(tree, Top::Home, "", &Changed(marks), &mut |walked| {
            out.push(match walked {
                Walked::Entry { path, name, folder, expanded, depth } => {
                    // A folder that is itself a change (a submodule at
                    // another commit) is marked as a file is.
                    let mark = marks.get(&path).copied();
                    let changed = if folder && mark.is_none() { under(marks, &path) } else { 0 };
                    TreeRow::Entry { path, name, folder, expanded, depth, mark, changed }
                }
                Walked::More { folder, hidden, depth } => TreeRow::More { folder, hidden, depth },
                Walked::Note { text, depth, .. } => TreeRow::Note { text, depth },
            });
        });
        out
    }
}

/// What a worktree's tree shows beyond its listings: not git's own
/// folder, and the files its changes name that are gone.
struct Changed<'a>(&'a BTreeMap<String, FileMark>);

impl Shows for Changed<'_> {
    fn lists(&self, name: &str) -> bool {
        name != GIT
    }

    /// What the changes name in `folder`, each a file, or a folder of
    /// them: the walk draws those its listing doesn't have.
    fn gone_from(&self, folder: &str) -> Vec<(String, bool)> {
        let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let mut named: BTreeMap<&str, bool> = BTreeMap::new();
        for rest in self.0.keys().filter_map(|p| p.strip_prefix(prefix.as_str())) {
            let (name, deeper) = rest.split_once('/').map_or((rest, false), |(name, _)| (name, true));
            *named.entry(name).or_insert(deeper) |= deeper;
        }
        named.into_iter().map(|(name, folder)| (name.to_string(), folder)).collect()
    }
}

/// How many of `marks` are under `folder`.
fn under(marks: &BTreeMap<String, FileMark>, folder: &str) -> usize {
    let prefix = format!("{folder}/");
    marks.keys().filter(|p| p.starts_with(&prefix)).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_client::files::{Entry, EntryKind};

    fn listing(folder: &str, names: &[(&str, EntryKind)]) -> Listing {
        Listing {
            folder: PathBuf::from(folder),
            entries: names
                .iter()
                .map(|(n, kind)| Entry { name: n.to_string(), kind: *kind, size: 0, link: false })
                .collect(),
            cut: false,
        }
    }

    fn names(rows: &[TreeRow]) -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                TreeRow::Entry { path, mark, changed, expanded, folder, .. } => {
                    let mark = mark.map(|m| format!(" {}", m.letter())).unwrap_or_default();
                    let count = if *folder {
                        format!(" ({changed}{})", if *expanded { ", open" } else { "" })
                    } else {
                        String::new()
                    };
                    format!("{path}{mark}{count}")
                }
                TreeRow::Note { text, .. } => format!("<{}>", text.in_english()),
                TreeRow::More { hidden, .. } => format!("<{hidden} more>"),
            })
            .collect()
    }

    fn opened() -> Tree {
        let (mut tree, asks) = Tree::new(MachineId::new("local"), PathBuf::from("/h/links"));
        assert_eq!(asks, ["/h/links"], "the worktree's own folder is listed at once");
        assert_eq!(names(&tree.rows(&BTreeMap::new())), ["<reading…>"]);
        let root = listing(
            "/h/links",
            &[("src", EntryKind::Folder), (".git", EntryKind::File), ("README.md", EntryKind::File)],
        );
        assert!(tree.asked("/h/links"));
        assert!(tree.on_listed("/h/links", Ok(root)).is_empty());
        tree
    }

    #[test]
    fn it_starts_at_the_worktree_folders_first_without_gits_own_folder() {
        let tree = opened();
        assert_eq!(names(&tree.rows(&BTreeMap::new())), ["src (0)", "README.md"]);
    }

    #[test]
    fn changed_files_are_marked_and_their_folders_open_with_their_count() {
        let mut tree = opened();
        let marks: BTreeMap<String, FileMark> = [
            ("src/links.rs".to_string(), FileMark::Added),
            ("src/old/gone.rs".to_string(), FileMark::Deleted),
            ("README.md".to_string(), FileMark::Modified),
            ("notes.txt".to_string(), FileMark::New),
        ]
        .into();
        let asks = tree.open_changed(marks.keys().map(String::as_str));
        assert_eq!(asks, ["/h/links/src", "/h/links/src/old"]);
        let src = listing("/h/links/src", &[("links.rs", EntryKind::File), ("main.rs", EntryKind::File)]);
        tree.on_listed("/h/links/src", Ok(src));
        // The deleted file's folder is gone with it: still drawn, from the diff.
        tree.on_listed("/h/links/src/old", Err(Refusal::NotThere("there is nothing at /h/links/src/old".into())));
        assert_eq!(
            names(&tree.rows(&marks)),
            [
                "src (2, open)",
                "src/old (1, open)",
                "src/old/gone.rs D",
                "src/links.rs A",
                "src/main.rs",
                "README.md M",
                "notes.txt new",
            ]
        );
        // Closed by hand, it stays closed when the changes are read again.
        assert!(tree.toggle("src").is_empty());
        assert!(tree.open_changed(marks.keys().map(String::as_str)).is_empty());
        assert_eq!(names(&tree.rows(&marks))[0], "src (2)");
    }

    #[test]
    fn a_changed_submodule_is_marked_and_counted_though_it_is_a_folder() {
        let (mut tree, _) = Tree::new(MachineId::new("local"), PathBuf::from("/h/links"));
        tree.on_listed("/h/links", Ok(listing("/h/links", &[("vendor", EntryKind::Folder)])));
        let marks: BTreeMap<String, FileMark> = [("vendor/lib".to_string(), FileMark::Modified)].into();
        assert_eq!(tree.open_changed(marks.keys().map(String::as_str)), ["/h/links/vendor"]);
        tree.on_listed("/h/links/vendor", Ok(listing("/h/links/vendor", &[("lib", EntryKind::Folder)])));
        assert_eq!(names(&tree.rows(&marks)), ["vendor (1, open)", "vendor/lib M (0)"]);
    }

    #[test]
    fn a_listing_it_never_asked_for_isnt_its_own() {
        let mut tree = opened();
        assert!(!tree.asked("/h/links"), "answered already");
        assert!(!tree.asked("/h/other"));
        assert_eq!(tree.read_again(), ["/h/links"]);
        assert!(tree.asked("/h/links"));
        tree.on_listed("/h/links", Ok(listing("/h/links", &[])));
        assert_eq!(names(&tree.rows(&BTreeMap::new())), ["<empty>"]);
    }

    #[test]
    fn a_folder_of_many_shows_its_first_rows_then_n_more_and_a_cut_listing_says_so_as_the_sidebar_does() {
        use crate::model::files::MAX_ROWS;
        let (mut tree, _) = Tree::new(MachineId::new("local"), PathBuf::from("/h/links"));
        let files: Vec<String> = (0..MAX_ROWS + 2).map(|n| format!("f{n:04}")).collect();
        let entries: Vec<(&str, EntryKind)> = files.iter().map(|f| (f.as_str(), EntryKind::File)).collect();
        let mut root = listing("/h/links", &entries);
        root.cut = true;
        tree.on_listed("/h/links", Ok(root));
        // A file that is gone counts as a row of its folder, as it is drawn.
        let marks = BTreeMap::from([("gone.rs".to_string(), FileMark::Deleted)]);
        let rows = names(&tree.rows(&marks));
        assert_eq!(rows.len(), MAX_ROWS + 2, "the first rows, N more, and the note");
        assert_eq!(rows[MAX_ROWS..], ["<3 more>", "<showing 502 of more>"]);
        tree.show_all("");
        let rows = names(&tree.rows(&marks));
        assert_eq!(rows.len(), MAX_ROWS + 4, "every row, and the note");
        assert_eq!(rows[MAX_ROWS + 1..], ["f0501", "gone.rs D", "<showing 502 of more>"]);
    }
}
