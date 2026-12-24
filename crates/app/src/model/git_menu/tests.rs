use super::navigation::{GitMenu, Pressed};
use super::*;
use crate::language::InEnglish as _;
use crate::model::layout::TabId;
use crate::model::machines::MachineId;
use yori_client::git::diff::{Change, FileDiff};
use yori_client::git::facts::Facts;
use yori_client::git::stash::StashEntry;
use yori_client::git::{File, Status, Write};

fn diff(path: &str) -> FileDiff {
    FileDiff {
        path: path.into(),
        from: None,
        change: Change::Modified,
        old_id: None,
        new_id: None,
        mode: None,
        binary: false,
        hunks: Vec::new(),
        whole: true,
    }
}

/// A view of a repository on `feat`, three commits in, with `origin` as
/// its remote and no upstream, nothing changed.
pub(crate) fn view() -> View {
    let mut v = View::new(MachineId::new("aaaa"), "studio".into(), "/r".into(), TabId(9), None);
    let mut read = Changes::default();
    *read.status_mut() = Status {
        root: "/r".into(),
        branch: Some("feat".into()),
        head: Some("3f2a9c1d0e8b7a6f".into()),
        ..Status::default()
    };
    *read.facts_mut() = Facts { remotes: vec!["origin".into()], ..Facts::default() };
    v.read = Some(read);
    v
}

/// As [`view`], `feat` tracking `origin/feat`.
pub(crate) fn tracking() -> View {
    let mut v = view();
    v.read.as_mut().unwrap().status_mut().upstream = Some("origin/feat".into());
    v
}

fn changed(v: &mut View, path: &str, kind: FileKind) {
    let file = File { path: path.into(), from: None, staged: '.', unstaged: 'M', kind, index: None };
    v.read.as_mut().unwrap().status_mut().files.push(file);
}

fn stashed(v: &mut View) {
    let stash = StashEntry { index: 0, subject: "WIP on feat: 3f2a9c1 tidy".into(), age: "2 hours ago".into() };
    v.read.as_mut().unwrap().facts_mut().stashes.push(stash);
}

fn reason(v: &View, entry: Entry) -> Option<String> {
    refusal(v, entry).in_english()
}

#[test]
fn the_menu_is_pull_push_fetch_then_the_changes_rows_then_its_three_submenus_each_after_a_divider() {
    let v = tracking();
    let labels: Vec<(String, bool)> = top(&v).iter().map(|r| (r.label.in_english(), r.divided)).collect();
    assert_eq!(
        labels,
        [
            ("Pull".into(), false),
            ("Push".into(), false),
            ("Fetch".into(), false),
            ("Stage all".into(), true),
            ("Unstage all".into(), false),
            ("Discard changes".into(), false),
            ("Commit".into(), true),
            ("Branch".into(), false),
            ("Stash".into(), false)
        ]
    );
    assert_eq!(top(&v)[6].name().in_english(), "Commit ▸", "a submenu's row says so");
    let commit: Vec<String> = sub(&v, Sub::Commit).iter().map(|r| r.label.in_english()).collect();
    assert_eq!(commit, ["Commit", "Amend last commit", "Undo last commit"]);
    let branch: Vec<String> = sub(&v, Sub::Branch).iter().map(|r| r.label.in_english()).collect();
    assert_eq!(branch, ["Switch branch…", "Create branch…", "Rename branch…", "Delete branch…", "Merge into current…"]);
    let stash: Vec<(String, bool)> = sub(&v, Sub::Stash).iter().map(|r| (r.label.in_english(), r.divided)).collect();
    assert_eq!(
        stash,
        [
            ("Stash".into(), false),
            ("Stash including new files".into(), false),
            ("Apply latest".into(), true),
            ("Pop latest".into(), false),
            ("Apply…".into(), true),
            ("Pop…".into(), false),
            ("Drop…".into(), false)
        ]
    );
}

#[test]
fn a_branch_with_no_upstream_is_published_and_pull_says_why_it_cant() {
    let v = view();
    assert_eq!(top(&v)[1].label.in_english(), "Publish branch");
    assert_eq!(sub(&v, Sub::Branch).last().map(|r| r.label.in_english()).as_deref(), Some("Publish branch"));
    assert_eq!(reason(&v, Entry::Pull).as_deref(), Some("feat has no upstream to pull from"));
    assert_eq!(reason(&v, Entry::Publish), None);
    assert_eq!(reason(&v, Entry::Fetch), None);
    // With no remote at all there is nowhere to push or fetch.
    let mut none = view();
    none.read.as_mut().unwrap().facts_mut().remotes.clear();
    assert_eq!(reason(&none, Entry::Publish).as_deref(), Some("no remote to push to"));
    assert_eq!(reason(&none, Entry::Fetch).as_deref(), Some("no remote to fetch from"));
    // A detached HEAD has no branch to pull, push or rename.
    let mut detached = tracking();
    detached.read.as_mut().unwrap().status_mut().branch = None;
    for entry in [Entry::Pull, Entry::Push, Entry::Publish, Entry::Rename] {
        assert_eq!(reason(&detached, entry).as_deref(), Some("no branch is checked out"), "{entry:?}");
    }
    assert_eq!(reason(&tracking(), Entry::Pull), None);
    assert_eq!(reason(&tracking(), Entry::Push), None);
}

#[test]
fn rows_that_write_wait_while_git_runs_or_before_the_first_read() {
    let mut v = tracking();
    v.writing = Some(Write::StageFile(vec!["a".into()]).into());
    for entry in [Entry::Pull, Entry::Fetch, Entry::Amend, Entry::Stash, Entry::Delete, Entry::Drop] {
        assert_eq!(reason(&v, entry).as_deref(), Some("git is still running"), "{entry:?}");
    }
    // The submenus still open, and the switcher's rows are its own.
    for entry in [Entry::Open(Sub::Stash), Entry::Switch, Entry::Create] {
        assert_eq!(reason(&v, entry), None, "{entry:?}");
    }
    let mut unread = view();
    unread.read = None;
    assert_eq!(reason(&unread, Entry::Fetch).as_deref(), Some("the changes haven't been read yet"));
}

#[test]
fn the_last_commit_cant_be_changed_once_it_is_on_the_upstream_or_undone_when_it_is_the_first() {
    let mut v = tracking();
    assert_eq!(reason(&v, Entry::Amend), None);
    assert_eq!(reason(&v, Entry::Undo), None);
    v.read.as_mut().unwrap().facts_mut().head_on_upstream = true;
    let why = "3f2a9c1 is on origin/feat: changing it would need a force push";
    assert_eq!(reason(&v, Entry::Amend).as_deref(), Some(why));
    assert_eq!(reason(&v, Entry::Undo).as_deref(), Some(why));
    let mut first = view();
    first.read.as_mut().unwrap().facts_mut().first_commit = true;
    assert_eq!(reason(&first, Entry::Amend), None, "the first commit can be amended");
    assert!(reason(&first, Entry::Undo).is_some_and(|why| why.starts_with("3f2a9c1 is the first commit")));
    // A merge commit isn't undone here; it can be amended.
    let mut merge = tracking();
    merge.read.as_mut().unwrap().facts_mut().head_is_merge = true;
    assert_eq!(reason(&merge, Entry::Undo).as_deref(), Some("3f2a9c1 is a merge commit: it can't be undone here"));
    assert_eq!(reason(&merge, Entry::Amend), None);
    let mut empty = view();
    empty.read.as_mut().unwrap().status_mut().head = None;
    for entry in [Entry::Amend, Entry::Undo, Entry::Merge, Entry::Delete] {
        assert_eq!(reason(&empty, entry).as_deref(), Some("there's no commit yet"), "{entry:?}");
    }
}

#[test]
fn stash_rows_are_dimmed_with_nothing_to_stash_or_no_stashes() {
    let mut v = view();
    assert_eq!(reason(&v, Entry::Stash).as_deref(), Some("there's nothing to stash"));
    assert_eq!(reason(&v, Entry::StashAll).as_deref(), Some("there's nothing to stash"));
    for entry in [Entry::ApplyLatest, Entry::PopLatest, Entry::Apply, Entry::Pop, Entry::Drop] {
        assert_eq!(reason(&v, entry).as_deref(), Some("there are no stashes"), "{entry:?}");
    }
    // A new file alone is stashed only with new files.
    changed(&mut v, "new.txt", FileKind::New);
    assert!(reason(&v, Entry::Stash).is_some());
    assert_eq!(reason(&v, Entry::StashAll), None);
    changed(&mut v, "notes.txt", FileKind::Changed);
    assert_eq!(reason(&v, Entry::Stash), None);
    stashed(&mut v);
    assert_eq!(reason(&v, Entry::Pop), None);
    assert_eq!(reason(&v, Entry::Drop), None);
}

#[test]
fn conflicts_stop_a_commit_an_amend_and_a_merge_until_resolved() {
    let mut v = tracking();
    v.read.as_mut().unwrap().staged_mut().push(diff("a.txt"));
    v.message = "fix".into();
    assert_eq!(reason(&v, Entry::Commit), None);
    v.message.clear();
    assert_eq!(reason(&v, Entry::Commit).as_deref(), Some("a commit needs a message"));
    v.read.as_mut().unwrap().staged_mut().clear();
    assert!(reason(&v, Entry::Commit).is_some_and(|why| why.starts_with("nothing is staged")));
    *v.read.as_mut().unwrap().conflicts_mut() = vec![diff("a.txt"), diff("b.txt")];
    for entry in [Entry::Commit, Entry::Amend, Entry::Undo, Entry::Merge] {
        assert_eq!(reason(&v, entry).as_deref(), Some("Resolve 2 conflicts first"), "{entry:?}");
    }
    assert_eq!(v.commit_label().in_english(), "Resolve 2 conflicts first");
}

#[test]
fn the_keys_move_past_dimmed_rows_open_a_submenu_and_close_it_before_the_menu() {
    let v = view();
    let mut menu = GitMenu::default();
    // Pull is dimmed (no upstream): the first key lands on Publish branch.
    assert_eq!(menu.key(&v, "down"), Pressed::Stay);
    assert_eq!(menu.row(&v, None).map(|r| r.label.in_english()).as_deref(), Some("Publish branch"));
    assert_eq!(menu.key(&v, "up"), Pressed::Stay);
    assert_eq!(menu.row(&v, None).map(|r| r.label.in_english()).as_deref(), Some("Stash"), "wrapped, past Pull");
    // → opens Stash ▸ on its first row that can run: none can, nothing is changed or stashed.
    menu.key(&v, "right");
    assert_eq!(menu.open, Some((Sub::Stash, None)));
    assert_eq!(menu.key(&v, "left"), Pressed::Stay);
    assert_eq!(menu.open, None);
    menu.key(&v, "up");
    menu.key(&v, "right");
    assert_eq!(menu.open, Some((Sub::Branch, Some(0))));
    menu.key(&v, "down");
    assert_eq!(menu.row(&v, None).map(|r| r.entry), Some(Entry::Create));
    assert_eq!(menu.key(&v, "enter"), Pressed::Pick);
    // Escape closes the submenu, then the menu.
    assert_eq!(menu.key(&v, "escape"), Pressed::Stay);
    assert_eq!((menu.open, menu.selected), (None, Some(7)), "back on Branch ▸");
    assert_eq!(menu.key(&v, "escape"), Pressed::Close);
}

#[test]
fn hovering_a_submenus_row_opens_it_beside_and_another_row_closes_it() {
    let v = tracking();
    let mut menu = GitMenu::default();
    menu.hover(&v, 8);
    assert_eq!(menu.open, Some((Sub::Stash, None)), "the keys aren't moved into it by the pointer");
    assert_eq!(menu.selected, Some(8));
    menu.hover(&v, 8);
    assert_eq!(menu.open, Some((Sub::Stash, None)));
    assert_eq!(menu.row(&v, Some((true, 0))).map(|r| r.entry), Some(Entry::Stash));
    menu.hover(&v, 6);
    assert_eq!(menu.open.map(|(s, _)| s), Some(Sub::Commit));
    menu.hover(&v, 0);
    assert_eq!((menu.open, menu.selected), (None, Some(0)));
    assert_eq!(menu.row(&v, Some((true, 0))), None, "no submenu, no row of one");
    assert_eq!(short_id("3f2a9c1d0e8b"), "3f2a9c1");
}
