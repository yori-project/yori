//! The git menu: the changes view's "⋯" button's
//! menu, in the pane menu's look. Pull, Push (or Publish branch) and
//! Fetch, a divider, then Commit ▸, Branch ▸ and Stash ▸, each a submenu
//! that opens beside its row. A row that can't run now is dimmed and says
//! why ([`refusal`]): the commands of Jump anywhere refuse with the same
//! words, so the rule lives here once.
//!
//! Nothing here runs git: a picked row goes to the window
//! (`Workspace::git_menu_pick`), which queues its action in the view.

use super::changes::View;
use yori_client::git::last_commit;
use yori_client::git::{Changes, Compare, FileKind};

/// A submenu of the git menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sub {
    /// Commit, Amend last commit, Undo last commit.
    Commit,
    /// Switch, Create, Rename, Delete, Merge into current, Publish.
    Branch,
    /// Stash, Apply, Pop and Drop.
    Stash,
}

/// What a row of the git menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// `git pull --ff-only`.
    Pull,
    /// `git push`, never forced.
    Push,
    /// `git push -u`, for a branch with no upstream.
    Publish,
    /// `git fetch`.
    Fetch,
    /// Opens a submenu beside the row.
    Open(Sub),
    /// The commit button's commit.
    Commit,
    /// Amend the last commit with what is staged.
    Amend,
    /// Undo the last commit, its changes kept staged.
    Undo,
    /// The branch switcher.
    Switch,
    /// The branch switcher, to name a new branch.
    Create,
    /// Rename the branch checked out.
    Rename,
    /// Delete a local branch git says is merged.
    Delete,
    /// Merge a branch into the one checked out.
    Merge,
    /// Stash the changes of tracked files.
    Stash,
    /// Stash new files too.
    StashAll,
    /// Apply the latest stash.
    ApplyLatest,
    /// Pop the latest stash.
    PopLatest,
    /// Pick a stash to apply.
    Apply,
    /// Pick a stash to pop.
    Pop,
    /// Pick a stash to drop, asked first.
    Drop,
}

/// The menu's own rows before its submenus', with what each says; the
/// second is Publish branch while the branch has no upstream.
const REMOTE: [(Entry, &str); 3] = [(Entry::Pull, "Pull"), (Entry::Push, "Push"), (Entry::Fetch, "Fetch")];
const PUBLISH: (Entry, &str) = (Entry::Publish, "Publish branch");
const SUBMENUS: [(Entry, &str); 3] =
    [(Entry::Open(Sub::Commit), "Commit"), (Entry::Open(Sub::Branch), "Branch"), (Entry::Open(Sub::Stash), "Stash")];
const COMMIT: [(Entry, &str); 3] =
    [(Entry::Commit, "Commit"), (Entry::Amend, "Amend last commit"), (Entry::Undo, "Undo last commit")];
const BRANCH: [(Entry, &str); 5] = [
    (Entry::Switch, "Switch branch…"),
    (Entry::Create, "Create branch…"),
    (Entry::Rename, "Rename branch…"),
    (Entry::Delete, "Delete branch…"),
    (Entry::Merge, "Merge into current…"),
];
/// Stash ▸, a divider before the third and the fifth.
const STASH: [(Entry, &str); 7] = [
    (Entry::Stash, "Stash"),
    (Entry::StashAll, "Stash including new files"),
    (Entry::ApplyLatest, "Apply latest"),
    (Entry::PopLatest, "Pop latest"),
    (Entry::Apply, "Apply…"),
    (Entry::Pop, "Pop…"),
    (Entry::Drop, "Drop…"),
];

/// One row, as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What it does.
    pub entry: Entry,
    /// What it says.
    pub label: &'static str,
    /// Why it can't run now: it is dimmed, and this is its tooltip.
    pub reason: Option<String>,
    /// A divider comes before it.
    pub divided: bool,
}

impl Row {
    /// The rows of `entries` in `view`, a divider before each of `divided`.
    fn all(view: &View, entries: &[(Entry, &'static str)], divided: &[usize]) -> Vec<Row> {
        let row = |(i, (entry, label)): (usize, &(Entry, &'static str))| Row {
            entry: *entry,
            label,
            reason: refusal(view, *entry),
            divided: divided.contains(&i),
        };
        entries.iter().enumerate().map(row).collect()
    }

    /// The row's name for a click and a screen reader: a submenu's row
    /// says so, as its arrow does to the eye.
    pub fn name(&self) -> String {
        match self.entry {
            Entry::Open(_) => format!("{} ▸", self.label),
            _ => self.label.to_string(),
        }
    }
}

/// Something of the git menu or a picker that can be clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// A row of the menu (`sub`: of the open submenu), by its place.
    Row {
        /// It is in the submenu.
        sub: bool,
        /// Its place among its rows.
        index: usize,
        /// It is dimmed: its label is why, shown as a tooltip.
        dimmed: bool,
    },
    /// A row of a picker, by its place among those shown.
    Pick(usize),
    /// A card itself.
    Card,
    /// Outside: a click closes what is open.
    Outside,
}

/// The menu's own rows.
pub fn top(view: &View) -> Vec<Row> {
    let mut entries = REMOTE.to_vec();
    if !has_upstream(view) {
        entries[1] = PUBLISH;
    }
    entries.extend(SUBMENUS);
    Row::all(view, &entries, &[REMOTE.len()])
}

/// A submenu's rows.
pub fn sub(view: &View, sub: Sub) -> Vec<Row> {
    match sub {
        Sub::Commit => Row::all(view, &COMMIT, &[]),
        Sub::Branch if has_upstream(view) => Row::all(view, &BRANCH, &[]),
        Sub::Branch => {
            let mut entries = BRANCH.to_vec();
            entries.push(PUBLISH);
            Row::all(view, &entries, &[])
        }
        Sub::Stash => Row::all(view, &STASH, &[2, 4]),
    }
}

fn has_upstream(view: &View) -> bool {
    view.read.as_ref().is_some_and(|r| r.status.upstream.is_some())
}

/// The first seven characters of a commit's id, as git shortens it.
pub fn short_id(id: &str) -> &str {
    &id[..id.len().min(7)]
}

/// Why `entry` can't run in `view` now, if it can't: its row is dimmed
/// with this as its tooltip, and its command is refused with it.
pub fn refusal(view: &View, entry: Entry) -> Option<String> {
    if matches!(entry, Entry::Open(_) | Entry::Switch | Entry::Create) {
        return None;
    }
    let Some(read) = &view.read else { return Some("the changes haven't been read yet".into()) };
    if view.busy() {
        return Some("git is still running".into());
    }
    match entry {
        Entry::Pull | Entry::Push | Entry::Publish | Entry::Fetch => remote_refusal(read, entry),
        Entry::Commit => commit_refusal(view, read),
        Entry::Amend | Entry::Undo => last_commit_refusal(read, entry),
        Entry::Rename | Entry::Delete | Entry::Merge => branch_refusal(read, entry),
        _ => stash_refusal(read, entry),
    }
}

fn remote_refusal(read: &Changes, entry: Entry) -> Option<String> {
    let st = &read.status;
    let none = read.facts.remotes.is_empty();
    match (entry, &st.branch) {
        (Entry::Fetch, _) => none.then(|| "no remote to fetch from".into()),
        (_, None) => Some("no branch is checked out".into()),
        (Entry::Pull, Some(branch)) if st.upstream.is_none() => Some(format!("{branch} has no upstream to pull from")),
        (Entry::Publish, _) if none => Some("no remote to push to".into()),
        _ => None,
    }
}

/// "1 conflict", "2 conflicts": what stops a commit until resolved.
pub fn conflicts(n: usize) -> String {
    format!("{n} conflict{}", if n == 1 { "" } else { "s" })
}

fn conflicts_first(read: &Changes) -> Option<String> {
    let n = read.conflicts.len();
    (n > 0).then(|| format!("resolve {} first", conflicts(n)))
}

fn commit_refusal(view: &View, read: &Changes) -> Option<String> {
    if view.compare != Compare::Uncommitted {
        return Some("show Uncommitted to commit".into());
    }
    if let Some(why) = conflicts_first(read) {
        return Some(why);
    }
    if read.staged.is_empty() {
        return Some("nothing is staged: tick a file, or stage a hunk".into());
    }
    view.message.trim().is_empty().then(|| "a commit needs a message".into())
}

fn last_commit_refusal(read: &Changes, entry: Entry) -> Option<String> {
    let Some(head) = &read.status.head else { return Some("there's no commit yet".into()) };
    if let Some(why) = conflicts_first(read) {
        return Some(why);
    }
    if entry == Entry::Undo && read.facts.first_commit {
        return Some(last_commit::first_commit(short_id(head)));
    }
    if entry == Entry::Undo && read.facts.head_is_merge {
        return Some(last_commit::merge_commit(short_id(head)));
    }
    match &read.status.upstream {
        Some(upstream) if read.facts.head_on_upstream => Some(last_commit::on_upstream(short_id(head), upstream)),
        _ => None,
    }
}

fn branch_refusal(read: &Changes, entry: Entry) -> Option<String> {
    let st = &read.status;
    if st.head.is_none() {
        return Some("there's no commit yet".into());
    }
    match entry {
        Entry::Rename if st.branch.is_none() => Some("no branch is checked out".into()),
        Entry::Merge => conflicts_first(read),
        _ => None,
    }
}

fn stash_refusal(read: &Changes, entry: Entry) -> Option<String> {
    let files = &read.status.files;
    let nothing = match entry {
        Entry::Stash => files.iter().all(|f| f.kind == FileKind::New),
        Entry::StashAll => files.is_empty(),
        _ => return read.facts.stashes.is_empty().then(|| "there are no stashes".into()),
    };
    nothing.then(|| "there's nothing to stash".into())
}

/// What a key leaves for the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// Nothing: the menu moved, or ignored it.
    Stay,
    /// Pick the row the keys are on.
    Pick,
    /// Close the menu.
    Close,
}

/// The git menu, while it's open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitMenu {
    /// The row the keys are on, among [`top`]'s.
    pub selected: Option<usize>,
    /// The submenu open beside its row, and the row the keys are on in it.
    pub open: Option<(Sub, Option<usize>)>,
}

impl GitMenu {
    /// The rows the keys move in: the open submenu's, else the menu's own.
    fn level(&self, view: &View) -> Vec<Row> {
        match self.open {
            Some((s, _)) => sub(view, s),
            None => top(view),
        }
    }

    /// Move the selection by one row, past the dimmed ones, wrapping.
    pub fn step(&mut self, view: &View, by: isize) {
        let rows = self.level(view);
        let n = rows.len() as isize;
        let now = match &self.open {
            Some((_, selected)) => *selected,
            None => self.selected,
        };
        let mut at = now.map_or(if by > 0 { -1 } else { n }, |s| s as isize);
        for _ in 0..n {
            at = (at + by).rem_euclid(n);
            if rows[at as usize].reason.is_none() {
                self.select(Some(at as usize));
                return;
            }
        }
    }

    fn select(&mut self, row: Option<usize>) {
        match &mut self.open {
            Some((_, selected)) => *selected = row,
            None => self.selected = row,
        }
    }

    /// Open `sub` beside its row, the keys on its first row that can run
    /// (`keyed`: opened by → or Enter; a hover leaves the keys where they are).
    pub fn open_sub(&mut self, view: &View, s: Sub, keyed: bool) {
        self.selected = top(view).iter().position(|r| r.entry == Entry::Open(s));
        let first = sub(view, s).iter().position(|r| r.reason.is_none());
        self.open = Some((s, first.filter(|_| keyed)));
    }

    /// A key, by its chord's name: the arrows move, → opens the
    /// submenu of the row the keys are on, ← closes it, Escape closes it,
    /// then the menu. What is left for the window to do.
    pub fn key(&mut self, view: &View, key: &str) -> Pressed {
        match key {
            "up" => self.step(view, -1),
            "down" => self.step(view, 1),
            "right" => self.open_selected(view),
            "left" => self.open = None,
            "escape" if self.open.is_none() => return Pressed::Close,
            "escape" => self.open = None,
            "enter" => return Pressed::Pick,
            _ => {}
        }
        Pressed::Stay
    }

    fn open_selected(&mut self, view: &View) {
        if self.open.is_none()
            && let Some(Row { entry: Entry::Open(sub), reason: None, .. }) = self.row(view, None)
        {
            self.open_sub(view, sub, true);
        }
    }

    /// The pointer is over row `index` of the menu's own rows: its submenu
    /// opens beside it, and another's closes.
    pub fn hover(&mut self, view: &View, index: usize) {
        match top(view).get(index).map(|r| r.entry) {
            Some(Entry::Open(s)) if self.open.map(|(open, _)| open) != Some(s) => self.open_sub(view, s, false),
            Some(Entry::Open(_)) | None => {}
            Some(_) => {
                self.open = None;
                self.selected = Some(index);
            }
        }
    }

    /// The row at `index` (`in_sub`: of the open submenu), or the one the
    /// keys are on for `None`.
    pub fn row(&self, view: &View, at: Option<(bool, usize)>) -> Option<Row> {
        let (in_sub, index) = match at {
            Some(at) => at,
            None => match self.open {
                Some((_, selected)) => (true, selected?),
                None => (false, self.selected?),
            },
        };
        let rows = match (in_sub, self.open) {
            (true, Some((s, _))) => sub(view, s),
            (true, None) => return None,
            (false, _) => top(view),
        };
        rows.into_iter().nth(index)
    }
}

#[cfg(test)]
pub(crate) mod tests;
