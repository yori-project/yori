use super::super::{List, View};
use super::{Made, discard_said, label, not_offered, question};
use crate::language::InEnglish as _;
use crate::model::layout::TabId;
use crate::model::machines::MachineId;
use std::collections::BTreeMap;
use yori_client::git::diff::{Change, FileDiff, Hunk, Line, LineKind};
use yori_client::git::{
    Changes, ChangesRead, DiscardKind, File, FileKind, IndexEntry, NotDiscarded, Status, WorkTree, Write,
};

/// A hunk changing line `at`.
fn hunk(at: u32) -> Hunk {
    let line = |kind, text: &str| Line { kind, text: text.into(), no_newline: false, raw: None };
    Hunk {
        old_start: at,
        old_len: 1,
        new_start: at,
        new_len: 1,
        section: String::new(),
        lines: vec![line(LineKind::Removed, "old"), line(LineKind::Added, "new")],
    }
}

fn diff(path: &str, change: Change, hunks: Vec<Hunk>) -> FileDiff {
    FileDiff {
        path: path.into(),
        from: None,
        change,
        old_id: Some("1111".into()),
        new_id: Some("2222".into()),
        mode: Some("100644".into()),
        binary: false,
        hunks,
        whole: true,
    }
}

/// `path` as the status lists it: git's letter for its work tree, and its
/// index entry (none for a new file).
fn listed(path: &str, unstaged: char, mode: Option<&str>) -> File {
    File {
        path: path.into(),
        from: None,
        staged: '.',
        unstaged,
        kind: if mode.is_none() { FileKind::New } else { FileKind::Changed },
        index: mode.map(|m| IndexEntry { mode: m.into(), id: "1111".into() }),
    }
}

fn file_id(id: &str) -> WorkTree {
    WorkTree::File { id: id.into(), executable: false }
}

/// A read of every kind of Not staged entry: a changed file of two hunks,
/// a new one, a deleted one, a file turned symlink (listed twice), a
/// repository of its own and an intent-to-add entry.
fn read() -> View {
    let files = vec![
        listed("two.txt", 'M', Some("100644")),
        listed("fresh.txt", '?', None),
        listed("doomed.txt", 'D', Some("100644")),
        listed("turned", 'T', Some("100644")),
        listed("inner/", '?', None),
        listed("marked.txt", 'A', Some("000000")),
        listed("odd\u{202e}txt.exe", 'M', Some("100644")),
    ];
    let unstaged = vec![
        diff("two.txt", Change::Modified, vec![hunk(2), hunk(19)]),
        diff("fresh.txt", Change::New, vec![hunk(1)]),
        diff("doomed.txt", Change::Deleted, vec![hunk(1)]),
        diff("turned", Change::Deleted, vec![hunk(1)]),
        diff("turned", Change::New, vec![hunk(1)]),
        diff("inner/", Change::New, Vec::new()),
        diff("marked.txt", Change::New, vec![hunk(1)]),
        diff("odd\u{202e}txt.exe", Change::Modified, vec![hunk(1)]),
    ];
    let work_ids = BTreeMap::from([
        ("two.txt".to_string(), file_id("2222")),
        ("fresh.txt".to_string(), file_id("3333")),
        ("doomed.txt".to_string(), WorkTree::Gone),
        ("turned".to_string(), WorkTree::Link { id: "4444".into() }),
        ("inner/".to_string(), WorkTree::Folder),
        ("marked.txt".to_string(), file_id("5555")),
        ("odd\u{202e}txt.exe".to_string(), file_id("6666")),
    ]);
    view_of(files, unstaged, work_ids)
}

fn view_of(files: Vec<File>, unstaged: Vec<FileDiff>, work_ids: BTreeMap<String, WorkTree>) -> View {
    let mut changes = Changes::default();
    *changes.status_mut() = Status { root: "/home/me/web".into(), files, ..Default::default() };
    *changes.unstaged_mut() = unstaged;
    *changes.work_ids_mut() = work_ids;
    let mut v = View::new(MachineId::new("aaaa"), "studio".into(), "/home/me/web".into(), TabId(9), None);
    assert!(v.want_read().is_some());
    assert!(v.on_read(Ok(ChangesRead::Repository(Box::new(changes)))).is_none());
    v
}

fn kind(v: &View, path: &str) -> Option<DiscardKind> {
    v.offer(path).map(|o| o.kind)
}

#[test]
fn a_changed_file_offers_discard_changes_a_new_one_delete_and_a_deleted_one_restore() {
    let v = read();
    assert_eq!(kind(&v, "two.txt"), Some(DiscardKind::Changes));
    assert_eq!(kind(&v, "fresh.txt"), Some(DiscardKind::Delete));
    assert_eq!(kind(&v, "doomed.txt"), Some(DiscardKind::Restore));
    let labels: Vec<_> =
        ["two.txt", "fresh.txt", "doomed.txt"].map(|p| label(kind(&v, p).unwrap()).in_english()).into();
    assert_eq!(labels, ["Discard changes", "Delete file", "Restore file"]);
}

#[test]
fn each_asks_first_but_restore_file_which_throws_nothing_away() {
    let v = read();
    let asked = |p: &str| question(&v.file_discard(p).unwrap()).in_english();
    assert_eq!(asked("two.txt").as_deref(), Some("Discard the changes to two.txt? This can't be undone."));
    assert_eq!(
        asked("fresh.txt").as_deref(),
        Some("Delete fresh.txt? It was never committed, so this can't be undone.")
    );
    assert_eq!(asked("doomed.txt"), None);
    assert_eq!(
        asked("odd\u{202e}txt.exe").as_deref(),
        Some("Discard the changes to odd\\u{202e}txt.exe? This can't be undone."),
        "a format character is written out, never shown raw"
    );
    let hunk = v.hunk_discard("two.txt", 1).unwrap();
    assert_eq!(question(&hunk).in_english().as_deref(), Some("Discard this hunk of two.txt? This can't be undone."));
}

#[test]
fn a_type_change_listed_twice_offers_one_discard_changes_on_both_rows() {
    let v = read();
    let rows: Vec<_> =
        v.files(List::Unstaged).iter().filter(|f| f.path == "turned").map(|f| kind(&v, &f.path)).collect();
    assert_eq!(rows, [Some(DiscardKind::Changes), Some(DiscardKind::Changes)]);
}

#[test]
fn a_repository_of_its_own_and_a_file_marked_to_be_added_offer_none() {
    let v = read();
    assert_eq!(kind(&v, "inner/"), None);
    assert_eq!(v.file_discard("inner/").unwrap_err().in_english(), "inner is a repository of its own: use a terminal");
    assert_eq!(kind(&v, "marked.txt"), None);
    assert_eq!(
        v.file_discard("marked.txt").unwrap_err().in_english(),
        "marked.txt is marked to be added: unstage it first"
    );
}

#[test]
fn every_discard_is_dimmed_and_refused_with_the_machines_own_words_while_it_cant_be_reached() {
    let mut v = read();
    v.unreachable = Some("studio is offline".into());
    assert_eq!(v.offer("two.txt").and_then(|o| o.dimmed).in_english().as_deref(), Some("studio is offline"));
    assert_eq!(v.file_discard("two.txt").unwrap_err().in_english(), "studio is offline");
    assert_eq!(v.hunk_discard("two.txt", 0).unwrap_err().in_english(), "studio is offline");
}

#[test]
fn only_a_changed_text_files_hunks_offer_discard_hunk_and_not_while_a_change_runs() {
    let mut v = read();
    assert!(v.hunk_offered("two.txt", 0) && v.hunk_offered("two.txt", 1));
    assert!(!v.hunk_offered("two.txt", 2) && !v.hunk_offered("fresh.txt", 0));
    assert_eq!(v.hunk_discard("two.txt", 2).unwrap_err().in_english(), "two.txt has no hunk 3");
    v.queue(Write::StageFile(vec!["fresh.txt".into()])).unwrap();
    assert_eq!(
        v.hunk_discard("two.txt", 0).unwrap_err().in_english(),
        "git is still making the last change: try again once it shows"
    );
}

#[test]
fn a_new_file_past_the_first_two_hundred_is_offered_delete_file_carrying_its_work_tree_id() {
    let mut files = Vec::new();
    let mut unstaged = Vec::new();
    let mut work_ids = BTreeMap::new();
    for n in 0..201 {
        let path = format!("new-{n:03}.txt");
        files.push(listed(&path, '?', None));
        let mut d = diff(&path, Change::New, if n < 200 { vec![hunk(1)] } else { Vec::new() });
        // Listed with no content, past those shown in full.
        d.whole = n < 200;
        unstaged.push(d);
        work_ids.insert(path, file_id(&format!("{n:04}")));
    }
    let v = view_of(files, unstaged, work_ids);
    let last = v.file_discard("new-200.txt").unwrap();
    assert_eq!(last.kind(), DiscardKind::Delete);
    let exec = last.exec(std::path::Path::new("/home/me/web"));
    assert!(exec.argv.iter().any(|a| a == "f 0200"), "the write checks its id: {:?}", exec.argv);
}

#[test]
fn the_menus_discard_acts_on_the_file_shown_in_not_staged() {
    let mut v = read();
    v.selected = Some((List::Unstaged, "fresh.txt".into()));
    assert_eq!(v.shown_not_staged(), Ok("fresh.txt".into()));
    v.selected = Some((List::Staged, "fresh.txt".into()));
    assert_eq!(v.shown_not_staged().in_english(), Err("select a file in Not staged first".into()));
}

#[test]
fn each_discard_not_made_says_why_naming_the_file_and_a_kept_copy() {
    let v = read();
    let d = v.file_discard("two.txt").unwrap();
    assert_eq!(discard_said(&d, Ok(Ok(()))), Ok(Made::Whole));
    assert_eq!(
        discard_said(&d, Ok(Err(NotDiscarded::Changed))).in_english(),
        Err("two.txt changed since it was read: read again".into())
    );
    assert_eq!(
        discard_said(&d, Ok(Err(NotDiscarded::NotRoundTrip))).in_english(),
        Err("its line endings or filter don't give its bytes back: discard the whole file".into())
    );
    let kept = NotDiscarded::Kept { copy: "evil\u{202e}txt.exe".into(), why: "no space left on device".into() };
    assert_eq!(
        discard_said(&d, Ok(Err(kept))).in_english(),
        Err("two.txt couldn't be written; your version was kept as evil\\u{202e}txt.exe: no space left on device"
            .into())
    );
    assert_eq!(
        discard_said(&d, Err("the machine didn't answer".into())).in_english(),
        Err("couldn't discard two.txt: the machine didn't answer".into())
    );
}

#[test]
fn every_reason_a_discard_isnt_offered_has_its_words_naming_the_file_as_it_is() {
    use yori_client::git::NotOffered::*;
    // A name holding what was once a placeholder stays as it is.
    let path = "a{hunk}.txt";
    let words = [
        (NotUncommitted, "show Uncommitted first"),
        (NotListed, "a{hunk}.txt isn't listed"),
        (Conflict, "a{hunk}.txt is a conflict: resolve it first"),
        (Submodule, "a submodule's changes are discarded inside it"),
        (NestedRepository, "a{hunk}.txt is a repository of its own: use a terminal"),
        (IntentToAdd, "a{hunk}.txt is marked to be added: unstage it first"),
        (Renamed, "a rename is discarded in a terminal"),
        (NotUtf8, "its name isn't UTF-8: use a terminal"),
        (NotReadWhole, "a{hunk}.txt wasn't read whole: use a terminal"),
        (TooBig, "a{hunk}.txt is too big to check: use a terminal"),
        (NotChecked, "a{hunk}.txt couldn't be checked: read again"),
        (NotAFile, "a{hunk}.txt isn't a file"),
        (NotModified, "only a changed text file's hunks are discarded one by one"),
        (NoSuchHunk, "a{hunk}.txt has no hunk 3"),
        (HunkTooBig, "that hunk is too big to discard on its own: discard the file"),
    ];
    for (why, said) in words {
        assert_eq!(not_offered(why, path, Some(2)).in_english(), said, "{why:?}");
    }
    assert_eq!(
        not_offered(NestedRepository, "inner/", None).in_english(),
        "inner is a repository of its own: use a terminal"
    );
}
