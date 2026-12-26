use super::super::{List, View};
use super::{Made, listed_said};
use crate::language::InEnglish as _;
use crate::model::layout::TabId;
use crate::model::machines::MachineId;
use yori_client::git::diff::{Change, FileDiff};
use yori_client::git::{Changes, ChangesRead, Compare, List as ListOf, Listed};

fn file(path: &str, change: Change) -> FileDiff {
    FileDiff {
        path: path.into(),
        from: match change {
            Change::Renamed => Some("old.rs".into()),
            Change::Copied => Some("src.rs".into()),
            _ => None,
        },
        change,
        old_id: None,
        new_id: None,
        mode: None,
        binary: false,
        hunks: Vec::new(),
        whole: true,
    }
}

/// A view read with `staged` and `unstaged`, cut or not.
fn read(staged: Vec<FileDiff>, unstaged: Vec<FileDiff>, cut: bool) -> View {
    let mut changes = Changes::default();
    *changes.status_mut() = yori_client::git::Status { root: "/home/me/web".into(), ..Default::default() };
    *changes.staged_mut() = staged;
    *changes.unstaged_mut() = unstaged;
    changes.set_cut(cut);
    let mut v = View::new(MachineId::new("aaaa"), "studio".into(), "/home/me/web".into(), TabId(9), None);
    assert!(v.want_read().is_some());
    assert!(v.on_read(Ok(ChangesRead::Repository(Box::new(changes)))).is_none());
    v
}

#[test]
fn stage_all_and_unstage_all_send_each_file_as_its_checkbox_would() {
    let v = read(
        vec![file("new.rs", Change::Renamed), file("copy.rs", Change::Copied), file("lib.rs", Change::Modified)],
        vec![
            file("a.txt", Change::Modified),
            file("b.txt", Change::Deleted),
            file("c.txt", Change::New),
            file("moved.rs", Change::Renamed),
        ],
        false,
    );
    let sent = |list| v.all_write(list).map(|w| (w.list(), w.paths().to_vec()));
    let paths = |p: &[&str]| p.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    // A Not staged rename's old name isn't staged; a copy's source isn't
    // unstaged; a staged rename's old name is, as its checkbox does.
    assert_eq!(sent(List::Unstaged), Ok((ListOf::Stage, paths(&["a.txt", "b.txt", "c.txt", "moved.rs"]))));
    assert_eq!(sent(List::Staged), Ok((ListOf::Unstage, paths(&["new.rs", "old.rs", "copy.rs", "lib.rs"]))));
    for (list, f) in [(List::Unstaged, "moved.rs"), (List::Staged, "new.rs"), (List::Staged, "copy.rs")] {
        let one = match v.file_write(list, f).unwrap() {
            yori_client::git::Write::StageFile(p) | yori_client::git::Write::UnstageFile(p) => p,
            other => panic!("{other:?}"),
        };
        let all = sent(list).unwrap().1;
        assert!(one.iter().all(|p| all.contains(p)), "{f}: {one:?} in {all:?}");
    }
    assert_eq!(v.all_button(List::Unstaged), Some(super::AllButton { dimmed: None }));
    assert_eq!(v.all_button(List::Staged), Some(super::AllButton { dimmed: None }));
}

#[test]
fn neither_is_drawn_for_an_empty_list_another_list_or_another_compare() {
    let v = read(Vec::new(), vec![file("a.txt", Change::Modified)], false);
    assert_eq!(v.all_button(List::Staged), None, "Staged is empty");
    assert!(v.all_button(List::Unstaged).is_some());
    assert_eq!(v.all_button(List::Conflicts), None);
    let mut branch = v.clone();
    branch.compare = Compare::Branch;
    assert_eq!(branch.all_button(List::Unstaged), None, "only in Uncommitted");
}

#[test]
fn dimmed_first_for_reach_then_for_a_cut_read_then_for_a_repository_of_its_own() {
    let mut v = read(vec![file("s.txt", Change::Modified)], vec![file("inner/", Change::New)], true);
    v.unreachable = Some("studio is offline".into());
    let dimmed = |v: &View, l| v.all_button(l).and_then(|b| b.dimmed);
    assert_eq!(dimmed(&v, List::Unstaged).in_english().as_deref(), Some("studio is offline"));
    v.unreachable = None;
    assert_eq!(dimmed(&v, List::Unstaged).in_english().as_deref(), Some("not every change is listed: use a terminal"));
    assert_eq!(dimmed(&v, List::Staged).in_english().as_deref(), Some("not every change is listed: use a terminal"));
    v.read.as_mut().unwrap().set_cut(false);
    assert_eq!(
        dimmed(&v, List::Unstaged).in_english().as_deref(),
        Some("inner is a repository of its own: use a terminal")
    );
    assert_eq!(dimmed(&v, List::Staged), None, "Unstage all never refuses one");
}

#[test]
fn a_repository_of_its_own_is_refused_by_its_checkbox_too() {
    let v = read(Vec::new(), vec![file("inner/", Change::New), file("a.txt", Change::New)], false);
    assert_eq!(
        v.file_write(List::Unstaged, "inner/").in_english(),
        Err("inner is a repository of its own: use a terminal".into())
    );
    assert!(v.file_write(List::Unstaged, "a.txt").is_ok());
}

#[test]
fn a_cut_read_says_so_before_too_many_files_and_too_many_are_refused_before_anything_runs() {
    // Past the exec's 1 MiB input: 5,000 paths of 250 bytes.
    let many: Vec<FileDiff> = (0..5_000).map(|n| file(&format!("{n:0>250}"), Change::New)).collect();
    let mut v = read(Vec::new(), many, true);
    assert_eq!(v.all_write(List::Unstaged).unwrap_err().in_english(), "not every change is listed: use a terminal");
    v.read.as_mut().unwrap().set_cut(false);
    assert_eq!(v.all_write(List::Unstaged).unwrap_err().in_english(), "too many files at once: use a terminal");
}

#[test]
fn the_menus_rows_are_refused_with_why_where_no_icon_is_drawn() {
    let mut v = read(Vec::new(), vec![file("a.txt", Change::Modified)], false);
    assert_eq!(v.all_write(List::Staged).unwrap_err().in_english(), "there's nothing to unstage");
    v.compare = Compare::Branch;
    assert_eq!(v.all_write(List::Unstaged).unwrap_err().in_english(), "show Uncommitted first");
}

#[test]
fn files_passed_over_are_counted_and_nothing_is_said_when_there_were_none() {
    let said = |gone, unnamed| match listed_said(Listed { gone, unnamed }) {
        Made::InPart(said) => said.in_english(),
        made => format!("{made:?}"),
    };
    assert_eq!(said(0, 0), "Whole");
    assert_eq!(said(1, 0), "1 listed file was gone: read again");
    assert_eq!(said(2, 3), "2 listed files were gone: read again · 3 listed files' names aren't UTF-8: use a terminal");
}

#[test]
fn too_many_staged_files_are_refused_unstaging_too() {
    let many: Vec<FileDiff> = (0..5_000).map(|n| file(&format!("{n:0>250}"), Change::New)).collect();
    let v = read(many, Vec::new(), false);
    assert_eq!(v.all_write(List::Staged).unwrap_err().in_english(), "too many files at once: use a terminal");
}

#[test]
fn unstage_all_before_the_first_commit_sends_every_new_file() {
    let mut v = read(vec![file("a.txt", Change::New), file("b.txt", Change::New)], Vec::new(), false);
    // No commit yet: git unstages from the empty tree.
    v.read.as_mut().unwrap().status_mut().head = None;
    assert_eq!(v.all_button(List::Staged), Some(super::AllButton { dimmed: None }));
    let write = v.all_write(List::Staged).unwrap();
    assert_eq!((write.list(), write.paths()), (ListOf::Unstage, &["a.txt".to_string(), "b.txt".to_string()][..]));
}
