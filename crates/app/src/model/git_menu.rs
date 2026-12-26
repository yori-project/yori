//! The git menu: the changes view's "⋯" button's
//! menu, in the pane menu's look. Pull, Push (or Publish branch) and
//! Fetch, a divider, Stage all, Unstage all and the shown file's Discard,
//! a divider, then Commit ▸, Branch ▸ and Stash ▸, each a submenu
//! that opens beside its row. A row that can't run now is dimmed and says
//! why ([`refusal`]): the commands of Jump anywhere refuse with the same
//! words, so the rule lives here once.
//!
//! Nothing here runs git: a picked row goes to the window
//! (`Workspace::git_menu_pick`), which queues its action in the view.

pub mod navigation;

use super::changes::{List, View, discard_label};
use crate::language::messages::{changes, commands, refusals};
use crate::language::{Message, Said, Theirs};
use yori_client::git::DiscardKind;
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
    /// Stage every file Not staged lists.
    StageAll,
    /// Unstage every file Staged lists.
    UnstageAll,
    /// Discard the shown Not staged file's changes, asked first as its icon asks.
    Discard,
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

/// The menu's first rows, with what each says; the second is [`publish`]'s
/// while the branch has no upstream.
fn remote() -> [(Entry, Message); 3] {
    [(Entry::Pull, changes::pull()), (Entry::Push, changes::push()), (Entry::Fetch, changes::fetch())]
}

fn publish() -> (Entry, Message) {
    (Entry::Publish, changes::publish())
}

/// The changes' own rows, the last saying what the shown file's `discard`
/// does.
fn of_the_files(discard: Message) -> [(Entry, Message); 3] {
    [(Entry::StageAll, commands::stage_all()), (Entry::UnstageAll, commands::unstage_all()), (Entry::Discard, discard)]
}

fn submenus() -> [(Entry, Message); 3] {
    [
        (Entry::Open(Sub::Commit), changes::commit()),
        (Entry::Open(Sub::Branch), changes::branch()),
        (Entry::Open(Sub::Stash), changes::stash()),
    ]
}

fn of_commit() -> [(Entry, Message); 3] {
    [
        (Entry::Commit, changes::commit()),
        (Entry::Amend, commands::git_amend()),
        (Entry::Undo, commands::git_undo_commit()),
    ]
}

fn of_branch() -> [(Entry, Message); 5] {
    [
        (Entry::Switch, changes::switch()),
        (Entry::Create, changes::create()),
        (Entry::Rename, changes::rename()),
        (Entry::Delete, changes::delete()),
        (Entry::Merge, changes::merge()),
    ]
}

/// Stash ▸, a divider before the third and the fifth.
fn of_stash() -> [(Entry, Message); 7] {
    [
        (Entry::Stash, changes::stash()),
        (Entry::StashAll, changes::stash_all()),
        (Entry::ApplyLatest, changes::apply_latest()),
        (Entry::PopLatest, changes::pop_latest()),
        (Entry::Apply, changes::apply()),
        (Entry::Pop, changes::pop()),
        (Entry::Drop, changes::drop()),
    ]
}

/// One row, as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What it does.
    pub entry: Entry,
    /// What it says.
    pub label: Message,
    /// Why it can't run now: it is dimmed, and this is its tooltip.
    pub reason: Option<Said>,
    /// A divider comes before it.
    pub divided: bool,
}

impl Row {
    /// The rows of `entries` in `view`, a divider before each of `divided`.
    fn all(view: &View, entries: impl IntoIterator<Item = (Entry, Message)>, divided: &[usize]) -> Vec<Row> {
        let row = |(i, (entry, label)): (usize, (Entry, Message))| Row {
            entry,
            label,
            reason: refusal(view, entry),
            divided: divided.contains(&i),
        };
        entries.into_iter().enumerate().map(row).collect()
    }

    /// The row's name for a click and a screen reader: a submenu's row
    /// says so, as its arrow does to the eye.
    pub fn name(&self) -> Message {
        match self.entry {
            Entry::Open(_) => changes::submenu(self.label.clone()),
            _ => self.label.clone(),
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
    let mut remote = remote();
    if !has_upstream(view) {
        remote[1] = publish();
    }
    let offered = view.shown_not_staged().ok().and_then(|path| view.offer(&path));
    let files = of_the_files(discard_label(offered.map_or(DiscardKind::Changes, |offer| offer.kind)));
    let divided = [remote.len(), remote.len() + files.len()];
    Row::all(view, remote.into_iter().chain(files).chain(submenus()), &divided)
}

/// A submenu's rows.
pub fn sub(view: &View, sub: Sub) -> Vec<Row> {
    match sub {
        Sub::Commit => Row::all(view, of_commit(), &[]),
        Sub::Branch if has_upstream(view) => Row::all(view, of_branch(), &[]),
        Sub::Branch => Row::all(view, of_branch().into_iter().chain([publish()]), &[]),
        Sub::Stash => Row::all(view, of_stash(), &[2, 4]),
    }
}

fn has_upstream(view: &View) -> bool {
    view.read.as_ref().is_some_and(|r| r.status().upstream.is_some())
}

/// The first seven characters of a commit's id, as git shortens it.
pub fn short_id(id: &str) -> &str {
    &id[..id.len().min(7)]
}

/// Why `entry` can't run in `view` now, if it can't: its row is dimmed
/// with this as its tooltip, and its command is refused with it.
pub fn refusal(view: &View, entry: Entry) -> Option<Said> {
    match entry {
        Entry::Open(_) | Entry::Switch | Entry::Create => return None,
        // A change waits its turn in the queue: never refused as busy.
        Entry::StageAll | Entry::UnstageAll | Entry::Discard => return changes_refusal(view, entry),
        _ => {}
    }
    let Some(read) = &view.read else { return Some(refusals::changes_unread().into()) };
    if view.busy() {
        return Some(refusals::git_running().into());
    }
    match entry {
        Entry::Pull | Entry::Push | Entry::Publish | Entry::Fetch => remote_refusal(read, entry),
        Entry::Commit => commit_refusal(view, read),
        Entry::Amend | Entry::Undo => last_commit_refusal(read, entry),
        Entry::Rename | Entry::Delete | Entry::Merge => branch_refusal(read, entry),
        _ => stash_refusal(read, entry),
    }
}

/// Why Stage all, Unstage all or the shown file's Discard can't run, in
/// the words its icon's tooltip and its command use.
fn changes_refusal(view: &View, entry: Entry) -> Option<Said> {
    match entry {
        Entry::StageAll => view.all_write(List::Unstaged).err(),
        Entry::UnstageAll => view.all_write(List::Staged).err(),
        _ => view.shown_discard().err(),
    }
}

fn remote_refusal(read: &Changes, entry: Entry) -> Option<Said> {
    let st = &read.status();
    let none = read.facts().remotes.is_empty();
    match (entry, &st.branch) {
        (Entry::Fetch, _) => none.then(|| refusals::no_remote_to_fetch().into()),
        (_, None) => Some(refusals::no_branch().into()),
        (Entry::Pull, Some(branch)) if st.upstream.is_none() => {
            Some(refusals::no_upstream(Theirs::name(branch)).into())
        }
        (Entry::Publish, _) if none => Some(refusals::no_remote_to_push().into()),
        _ => None,
    }
}

fn conflicts_first(read: &Changes) -> Option<Said> {
    let n = read.conflicts().len();
    (n > 0).then(|| changes::resolve_first(n as u64).into())
}

fn commit_refusal(view: &View, read: &Changes) -> Option<Said> {
    if view.compare != Compare::Uncommitted {
        return Some(refusals::show_uncommitted().into());
    }
    if let Some(why) = conflicts_first(read) {
        return Some(why);
    }
    if read.staged().is_empty() {
        return Some(refusals::nothing_staged().into());
    }
    view.message.trim().is_empty().then(|| refusals::commit_needs_message().into())
}

fn last_commit_refusal(read: &Changes, entry: Entry) -> Option<Said> {
    let Some(head) = &read.status().head else { return Some(refusals::no_commit().into()) };
    if let Some(why) = conflicts_first(read) {
        return Some(why);
    }
    if entry == Entry::Undo && read.facts().first_commit {
        return Some(refusals::first_commit(Theirs::code(short_id(head))).into());
    }
    if entry == Entry::Undo && read.facts().head_is_merge {
        return Some(refusals::merge_commit(Theirs::code(short_id(head))).into());
    }
    match &read.status().upstream {
        Some(upstream) if read.facts().head_on_upstream => {
            Some(refusals::commit_on_upstream(Theirs::code(short_id(head)), Theirs::name(upstream)).into())
        }
        _ => None,
    }
}

fn branch_refusal(read: &Changes, entry: Entry) -> Option<Said> {
    let st = &read.status();
    if st.head.is_none() {
        return Some(refusals::no_commit().into());
    }
    match entry {
        Entry::Rename if st.branch.is_none() => Some(refusals::no_branch().into()),
        Entry::Merge => conflicts_first(read),
        _ => None,
    }
}

fn stash_refusal(read: &Changes, entry: Entry) -> Option<Said> {
    let files = &read.status().files;
    let nothing = match entry {
        Entry::Stash => files.iter().all(|f| f.kind == FileKind::New),
        Entry::StashAll => files.is_empty(),
        _ => return read.facts().stashes.is_empty().then(|| refusals::no_stashes().into()),
    };
    nothing.then(|| refusals::nothing_to_stash().into())
}

#[cfg(test)]
pub(crate) mod tests;
