use super::super::super::tests::{T, connected_one};
use crate::model::changes::{GitDone, GitJob, Hit, List};
use crate::model::commands::{Command, Git};
use crate::model::layout::PaneId;
use crate::model::workspace::Asked;
use crate::model::workspace::effect::Effect;
use std::collections::BTreeMap;
use yori_client::git::diff::{Change, FileDiff, Hunk, Line, LineKind};
use yori_client::git::{
    Changes, ChangesRead, Compare, DiscardKind, File, FileKind, IndexEntry, List as ListOf, Listed, NotDiscarded,
    Status, WorkTree,
};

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

fn diff(path: &str, change: Change, hunks: usize) -> FileDiff {
    FileDiff {
        path: path.into(),
        from: None,
        change,
        old_id: Some("1111".into()),
        new_id: Some("2222".into()),
        mode: Some("100644".into()),
        binary: false,
        hunks: (0..hunks as u32).map(|n| hunk(2 + n * 10)).collect(),
        whole: true,
    }
}

fn listed(path: &str, unstaged: char, new: bool) -> File {
    File {
        path: path.into(),
        from: None,
        staged: '.',
        unstaged,
        kind: if new { FileKind::New } else { FileKind::Changed },
        index: (!new).then(|| IndexEntry { mode: "100644".into(), id: "1111".into() }),
    }
}

/// The changes view of `/r`, read: two.txt changed in two hunks, fresh.txt
/// new, doomed.txt deleted; a.txt staged.
fn view() -> (T, PaneId) {
    let (mut w, pane) = connected_one();
    super::super::super::tests::live(&mut w, pane, "/r");
    w.run(Command::Git(Git::OpenChanges), &[]).unwrap();
    let view = w.layout.stored_focus().unwrap();
    reads(&mut w, view, read_of("2222"));
    w.take_effects();
    (w, view)
}

/// `view` reads `read`.
fn reads(w: &mut T, view: PaneId, read: Changes) {
    let local = w.machines.local_id().clone();
    let job = GitJob::Changes { folder: "/r".into(), compare: Compare::Uncommitted };
    w.on_git_done(Some(view), &local, job, Ok(GitDone::Changes(ChangesRead::Repository(Box::new(read)))));
}

/// The read [`view`] shows, two.txt's work tree id `two`.
fn read_of(two: &str) -> Changes {
    let work = |id: &str| WorkTree::File { id: id.into(), executable: false };
    let mut read = Changes::default();
    *read.status_mut() = Status {
        root: "/r".into(),
        branch: Some("main".into()),
        files: vec![listed("two.txt", 'M', false), listed("fresh.txt", '?', true), listed("doomed.txt", 'D', false)],
        ..Status::default()
    };
    *read.staged_mut() = vec![diff("a.txt", Change::Modified, 1)];
    *read.unstaged_mut() = vec![
        diff("two.txt", Change::Modified, 2),
        diff("fresh.txt", Change::New, 1),
        diff("doomed.txt", Change::Deleted, 1),
    ];
    *read.work_ids_mut() = BTreeMap::from([
        ("two.txt".into(), work(two)),
        ("fresh.txt".into(), work("3333")),
        ("doomed.txt".into(), WorkTree::Gone),
    ]);
    read
}

fn git_jobs(w: &mut T) -> Vec<GitJob> {
    w.take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Git { job, .. } => Some(job),
            _ => None,
        })
        .collect()
}

fn discards(jobs: &[GitJob]) -> Vec<(String, DiscardKind)> {
    jobs.iter()
        .filter_map(|j| match j {
            GitJob::Discard { discard, .. } => Some((discard.path().to_string(), discard.kind())),
            _ => None,
        })
        .collect()
}

#[test]
fn delete_file_asks_first_cancel_changes_nothing_and_confirming_sends_what_was_read() {
    let (mut w, view) = view();
    w.changes_click(view, Hit::Discard("fresh.txt".into()));
    let prompt = w.win().prompt.clone().expect("asked");
    assert_eq!(prompt.text.in_english(), "Delete fresh.txt? It was never committed, so this can't be undone.");
    assert_eq!(prompt.confirm.in_english(), "Delete file");
    assert!(git_jobs(&mut w).is_empty(), "nothing runs while it asks");
    w.answer(false);
    assert!(w.win().prompt.is_none() && git_jobs(&mut w).is_empty());
    w.changes_click(view, Hit::Discard("fresh.txt".into()));
    w.answer(true);
    assert_eq!(discards(&git_jobs(&mut w)), [("fresh.txt".to_string(), DiscardKind::Delete)]);
}

#[test]
fn restore_file_asks_nothing() {
    let (mut w, view) = view();
    w.changes_click(view, Hit::Discard("doomed.txt".into()));
    assert!(w.win().prompt.is_none());
    assert_eq!(discards(&git_jobs(&mut w)), [("doomed.txt".to_string(), DiscardKind::Restore)]);
}

#[test]
fn a_discard_refused_as_changed_names_the_file_and_reads_again() {
    let (mut w, view) = view();
    w.changes_click(view, Hit::Discard("two.txt".into()));
    w.answer(true);
    let job = git_jobs(&mut w).remove(0);
    let local = w.machines.local_id().clone();
    w.on_git_done(Some(view), &local, job, Ok(GitDone::Discarded(Err(NotDiscarded::Changed))));
    let said = w.changes[&view].said.clone().unwrap();
    assert_eq!((said.ok, said.text.in_english().as_str()), (false, "two.txt changed since it was read: read again"));
    assert!(git_jobs(&mut w).iter().any(|j| matches!(j, GitJob::Changes { .. })), "read again");
}

#[test]
fn a_hunk_named_without_its_number_is_told_how_that_same_command_names_one() {
    let (mut w, _) = view();
    for g in [Git::StageHunk, Git::UnstageHunk, Git::DiscardHunk] {
        let command = Command::Git(g);
        let usage = format!("use it as `{} <file> <number>`", command.id());
        for args in [vec!["two.txt".to_string()], vec!["two.txt".into(), "0".into()]] {
            assert_eq!(w.run(command, &args).unwrap_err().in_english(), usage);
        }
    }
}

#[test]
fn discard_hunk_by_command_asks_about_that_hunk() {
    let (mut w, _) = view();
    w.run(Command::Git(Git::DiscardHunk), &["two.txt".into(), "2".into()]).unwrap();
    assert_eq!(
        w.win().prompt.clone().unwrap().text.in_english(),
        "Discard this hunk of two.txt? This can't be undone."
    );
    w.answer(true);
    assert_eq!(discards(&git_jobs(&mut w)), [("two.txt".to_string(), DiscardKind::Hunk)]);
    assert_eq!(
        w.run(Command::Git(Git::DiscardHunk), &["two.txt".into(), "3".into()]).unwrap_err().in_english(),
        "git is still making the last change: try again once it shows"
    );
}

#[test]
fn stage_all_clicked_while_a_change_runs_waits_its_turn_then_says_what_was_gone() {
    let (mut w, view) = view();
    w.changes_click(view, Hit::Check(List::Unstaged, "two.txt".into()));
    let first = git_jobs(&mut w).remove(0);
    w.changes_click(view, Hit::StageAll);
    assert!(git_jobs(&mut w).is_empty(), "queued behind the running change");
    let local = w.machines.local_id().clone();
    w.on_git_done(Some(view), &local, first, Ok(GitDone::Written(String::new())));
    let jobs = git_jobs(&mut w);
    let list = jobs.iter().find(|j| matches!(j, GitJob::List { .. })).cloned().expect("Stage all runs next");
    let GitJob::List { write, .. } = &list else { panic!("{list:?}") };
    assert_eq!(
        (write.list(), write.paths()),
        (ListOf::Stage, &["two.txt", "fresh.txt", "doomed.txt"].map(String::from)[..])
    );
    w.on_git_done(Some(view), &local, list, Ok(GitDone::Listed(Listed { gone: 1, unnamed: 0 })));
    assert_eq!(w.changes[&view].said.clone().unwrap().text.in_english(), "1 listed file was gone: read again");
}

#[test]
fn the_git_menus_discard_row_needs_a_file_shown_in_not_staged() {
    let (mut w, view) = view();
    w.changes.get_mut(&view).unwrap().selected = Some((List::Staged, "a.txt".into()));
    assert_eq!(
        w.run(Command::Git(Git::DiscardFile), &[]).unwrap_err().in_english(),
        "select a file in Not staged first"
    );
    w.changes.get_mut(&view).unwrap().selected = Some((List::Unstaged, "two.txt".into()));
    w.run(Command::Git(Git::DiscardFile), &[]).unwrap();
    assert_eq!(w.win().prompt.clone().unwrap().confirm.in_english(), "Discard changes");
}

/// The git menu's rows as the view's `state` gives them.
fn menu_rows(w: &T) -> Vec<serde_json::Value> {
    let s = crate::model::state::state(w, &crate::model::state::UiFacts::default());
    s["changes"]["menu"]["items"].as_array().cloned().unwrap_or_default()
}

/// The menu's Stage all, Unstage all and Discard rows: label and reason.
fn changes_rows(w: &T) -> Vec<(String, serde_json::Value)> {
    menu_rows(w)[3..6]
        .iter()
        .map(|r| (r["label"].as_str().unwrap_or_default().to_string(), r["reason"].clone()))
        .collect()
}

#[test]
fn the_question_holds_the_discard_of_the_read_it_was_asked_about() {
    let (mut w, view) = view();
    w.changes_click(view, Hit::Discard("two.txt".into()));
    let Some(Asked::Discard { discard: asked, .. }) = w.win().prompt.clone().map(|p| p.action) else { panic!("asked") };
    // Read again while it asks: two.txt's work tree id is another now.
    reads(&mut w, view, read_of("9999"));
    w.take_effects();
    assert_ne!(w.changes[&view].file_discard("two.txt").unwrap(), asked, "the new read's checks its own ids");
    w.answer(true);
    let sent: Vec<_> = git_jobs(&mut w)
        .into_iter()
        .filter_map(|j| match j {
            GitJob::Discard { discard, .. } => Some(discard),
            _ => None,
        })
        .collect();
    assert_eq!(sent, [asked]);
}

#[test]
fn a_hunks_discard_answered_while_a_change_runs_is_refused_saying_why() {
    let (mut w, view) = view();
    w.changes.get_mut(&view).unwrap().selected = Some((List::Unstaged, "two.txt".into()));
    w.changes_click(view, Hit::DiscardHunk(0));
    assert!(w.win().prompt.is_some(), "asked");
    w.changes_click(view, Hit::Check(List::Unstaged, "fresh.txt".into()));
    w.take_effects();
    w.answer(true);
    assert!(discards(&git_jobs(&mut w)).is_empty(), "not queued");
    assert_eq!(w.message_says().as_deref(), Some("git is still making the last change: try again once it shows"));
}

#[test]
fn the_view_dims_its_icons_and_rows_with_why_the_machine_cant_be_reached_before_anything_else() {
    let (mut w, view) = view();
    w.on_unavailable("yori isn't installed".into());
    w.bar_turn(std::time::Instant::now());
    let why = "not connected to the daemon";
    let s = crate::model::state::state(&w, &crate::model::state::UiFacts::default());
    let c = &s["changes"];
    assert_eq!((&c["stage_all"]["reason"], &c["unstage_all"]["reason"]), (&why.into(), &why.into()));
    let two = c["files"].as_array().unwrap().iter().find(|f| f["path"] == "two.txt").unwrap().clone();
    assert_eq!(two["discard"]["reason"], why);
    assert!(changes_rows(&w).iter().all(|(_, reason)| reason == why), "{:?}", changes_rows(&w));
    // Reach first, before "select a file", for the row and the bare command.
    w.changes.get_mut(&view).unwrap().selected = Some((List::Staged, "a.txt".into()));
    assert_eq!(changes_rows(&w)[2].1, why);
    assert_eq!(w.run(Command::Git(Git::DiscardFile), &[]).unwrap_err().in_english(), why);
}

#[test]
fn the_git_menus_changes_rows_say_why_and_the_discard_row_names_the_shown_files_kind() {
    let (mut w, view) = view();
    let none = serde_json::Value::Null;
    for (path, label) in [("two.txt", "Discard changes"), ("fresh.txt", "Delete file"), ("doomed.txt", "Restore file")]
    {
        w.changes.get_mut(&view).unwrap().selected = Some((List::Unstaged, path.into()));
        let rows = changes_rows(&w);
        assert_eq!(rows[2], (label.to_string(), none.clone()), "{path}");
        assert_eq!((&rows[0], &rows[1]), (&("Stage all".into(), none.clone()), &("Unstage all".into(), none.clone())));
    }
    w.changes.get_mut(&view).unwrap().selected = Some((List::Staged, "a.txt".into()));
    assert_eq!(changes_rows(&w)[2], ("Discard changes".into(), "select a file in Not staged first".into()));
    w.changes.get_mut(&view).unwrap().compare = Compare::Branch;
    let rows = changes_rows(&w);
    assert_eq!((&rows[0].1, &rows[1].1), (&"show Uncommitted first".into(), &"show Uncommitted first".into()));
}
