//! Walking a folder tree's listings into rows, top to bottom: each
//! folder's entries, an open folder's own under it, and what a folder
//! says in place of them or after them ("reading…", why it couldn't be
//! listed, "empty", "N more" past the cap, that a listing was cut). The
//! sidebar's folders and a worktrees tab's file tree are the same tree
//! ([`Tree`]) walked the same way, as is each open pin's tree from the
//! pin's folder; the tab adds what its changes name that no listing has
//! (a deleted file, a folder gone with its files).

use super::files::{Listed, MAX_ROWS, Top, Tree};
use super::sidebar::thousands;
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use yori_client::files::EntryKind;

/// One row of a walked tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Walked {
    /// A folder or a file.
    Entry {
        /// Its path as the tree draws it: its top's path joined with the
        /// names down to it.
        path: String,
        /// Its name.
        name: String,
        /// It is a folder.
        folder: bool,
        /// A folder drawn open.
        expanded: bool,
        /// How deep it is (0: in the top folder).
        depth: usize,
    },
    /// "N more" after a folder's first [`MAX_ROWS`] rows.
    More {
        /// The folder.
        folder: String,
        /// How many aren't drawn.
        hidden: usize,
        /// How deep its rows are.
        depth: usize,
    },
    /// What a folder says instead of (or after) its entries.
    Note {
        /// The folder.
        folder: String,
        /// The words.
        text: Said,
        /// How deep its rows are.
        depth: usize,
    },
}

/// What a walk shows of a tree beyond its listings.
pub trait Shows {
    /// Whether the listed entry called `name` is shown.
    fn lists(&self, name: &str) -> bool;

    /// What `folder` holds that its listing doesn't have, each with
    /// whether it is a folder: none, unless something else knows of files
    /// that are gone.
    fn gone_from(&self, _folder: &str) -> Vec<(String, bool)> {
        Vec::new()
    }
}

/// One entry of a folder, as walked: its name, whether it is a folder,
/// and whether its folder's listing has it.
type Child = (String, bool, bool);

/// The rows of `tree`'s tree from `top`, starting at `folder` as that
/// tree draws it ("" for home, a pin's folder for a pin), shown as `shows`
/// says, each given to `push`.
pub fn walk<S: Shows, P: FnMut(Walked)>(tree: &Tree, top: Top, folder: &str, shows: &S, push: &mut P) {
    Walk { tree, top, shows, push, recurse: true }.folder_rows(folder, 0);
}

/// Immediate rows of `folder` at depth 0 without recursing into subfolders
/// (used in Browse mode).
pub fn walk_flat<S: Shows, P: FnMut(Walked)>(tree: &Tree, top: Top, folder: &str, shows: &S, push: &mut P) {
    Walk { tree, top, shows, push, recurse: false }.folder_rows(folder, 0);
}

/// One walk of a tree: what is walked, from which top, how, and where its
/// rows go.
struct Walk<'a, S, P> {
    tree: &'a Tree,
    top: Top,
    shows: &'a S,
    push: &'a mut P,
    recurse: bool,
}

impl<S: Shows, P: FnMut(Walked)> Walk<'_, S, P> {
    /// The rows of `folder` (as the tree draws it), a folder that is
    /// there, `depth` levels deep, its open sub-folders' rows under each.
    fn folder_rows(&mut self, folder: &str, depth: usize) {
        let note = |text: Said| Walked::Note { folder: folder.to_string(), text, depth };
        let listing = match self.tree.listing(folder) {
            None | Some(Listed::Reading) => return (self.push)(note(files::reading().into())),
            Some(Listed::Failed(refusal)) => return (self.push)(note(refusal.words().clone())),
            Some(Listed::Done(listing)) => listing,
        };
        let listed = listing.entries.iter().filter(|e| self.shows.lists(&e.name));
        let mut children: Vec<Child> = listed.map(|e| (e.name.clone(), e.kind == EntryKind::Folder, true)).collect();
        with_gone(&mut children, self.shows.gone_from(folder));
        if children.is_empty() {
            let words = if listing.entries.is_empty() { files::empty() } else { files::only_hidden() };
            (self.push)(note(words.into()));
        }
        let all = self.tree.all_rows.contains(&self.tree.key(folder));
        for (n, child) in children.iter().enumerate() {
            if n == MAX_ROWS && !all {
                (self.push)(Walked::More { folder: folder.to_string(), hidden: children.len() - n, depth });
                break;
            }
            self.child_rows(folder, depth, child);
        }
        if listing.cut {
            (self.push)(note(files::showing_of_more(Theirs::number(thousands(listing.entries.len()))).into()));
        }
    }

    /// The row of `child` of `folder`, and its own rows under it when it
    /// is an open folder. A folder that is gone, known only from what it
    /// held, is always drawn open: nothing lists it.
    fn child_rows(&mut self, folder: &str, depth: usize, child: &Child) {
        let (name, is_folder, there) = child;
        let path = join(folder, name);
        let expanded = self.recurse && *is_folder && (!there || self.tree.is_expanded(self.top, &path));
        (self.push)(Walked::Entry { path: path.clone(), name: name.clone(), folder: *is_folder, expanded, depth });
        if expanded && *there {
            return self.folder_rows(&path, depth + 1);
        }
        let gone = if expanded { self.shows.gone_from(&path) } else { Vec::new() };
        for (name, is_folder) in gone {
            self.child_rows(&path, depth + 1, &(name, is_folder, false));
        }
    }
}

/// `name` in `folder`, as a tree draws it: a name alone in home (""),
/// else the folder's path and the name.
fn join(folder: &str, name: &str) -> String {
    match folder {
        "" => name.to_string(),
        f if f.ends_with('/') => format!("{f}{name}"),
        f => format!("{f}/{name}"),
    }
}

/// `children`, a folder's listed entries (folders first, by name, as
/// listings are kept), with those `gone` from it that it doesn't list,
/// in the same order.
fn with_gone(children: &mut Vec<Child>, gone: Vec<(String, bool)>) {
    let before = children.len();
    for (name, folder) in gone {
        if !children[..before].iter().any(|(listed, ..)| *listed == name) {
            children.push((name, folder, false));
        }
    }
    if children.len() > before {
        children.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    }
}
