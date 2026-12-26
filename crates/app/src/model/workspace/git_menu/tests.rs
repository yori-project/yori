use super::super::Effect;
use super::super::git_actions::tests::{actions_asked, done, opened, read_of};
use super::super::tests::T;
use super::*;
use crate::model::changes::{Hit as ViewHit, List};
use crate::model::git_actions::{FieldPurpose, Hit as HeaderHit};
use crate::model::git_menu::Sub;
use crate::model::git_menu::tests::{tracking, view};
use crate::model::git_picker::Purpose;
use yori_client::git::action::Action;
use yori_client::git::branch::BranchChange;
use yori_client::git::remote::Remote;
use yori_client::git::stash::Stash;
use yori_client::git::{Branch, Branches, File, FileKind, Write};

fn menu(w: &T) -> GitMenu {
    match w.git_over() {
        Some((_, Over::Menu(menu))) => menu.clone(),
        other => panic!("no menu open: {other:?}"),
    }
}

fn picker(w: &T) -> Picker {
    match w.git_over() {
        Some((_, Over::Picker(picker))) => picker.clone(),
        other => panic!("no picker open: {other:?}"),
    }
}

fn row(sub: bool, index: usize) -> Option<Hit> {
    Some(Hit::Row { sub, index, dimmed: false })
}

fn branches() -> Branches {
    let branch = |name: &str, current| Branch { name: name.into(), upstream: None, when: 1, current };
    Branches {
        root: "/r".into(),
        local: vec![branch("feat", true), branch("main", false), branch("old", false)],
        remote: Vec::new(),
        tracked: vec![branch("origin/main", false)],
    }
}

#[test]
fn the_menu_opens_from_its_button_and_a_picked_row_closes_it_and_runs() {
    let (mut w, pane) = opened(read_of(tracking()));
    assert!(w.git_over().is_none());
    w.changes_click(pane, ViewHit::Actions(HeaderHit::Menu));
    assert_eq!(menu(&w), GitMenu::default());
    // The keys: down to Pull, down to Push, Enter.
    w.git_over_key(Some("down"), "");
    w.git_over_key(Some("down"), "");
    assert_eq!(menu(&w).selected, Some(1));
    w.git_over_key(Some("enter"), "");
    assert!(w.git_over().is_none(), "picked: closed");
    assert_eq!(actions_asked(&w.take_effects()), [Action::Remote(Remote::Push)]);
    // While that runs every row that writes is dimmed: a click on one
    // does nothing, and the menu stays.
    w.open_git_menu(pane).unwrap();
    w.git_over_click(Some(Hit::Row { sub: false, index: 2, dimmed: true }));
    assert!(w.git_over().is_some() && actions_asked(&w.take_effects()).is_empty());
    // A click outside closes it, and so does Escape.
    w.git_over_click(Some(Hit::Outside));
    assert!(w.git_over().is_none());
    w.open_git_menu(pane).unwrap();
    w.git_over_key(Some("escape"), "");
    assert!(w.git_over().is_none());
    done(&mut w, pane, Action::Remote(Remote::Push), Ok(""));
}

#[test]
fn a_submenu_opens_beside_its_row_on_hover_a_click_or_the_right_arrow() {
    let (mut w, pane) = opened(read_of(tracking()));
    w.open_git_menu(pane).unwrap();
    w.git_menu_hover(&Hit::Row { sub: false, index: 7, dimmed: false });
    assert_eq!(menu(&w).open, Some((Sub::Branch, None)));
    w.git_menu_hover(&Hit::Row { sub: false, index: 0, dimmed: false });
    assert_eq!(menu(&w).open, None, "another row closes it");
    w.git_over_click(row(false, 6));
    assert_eq!(menu(&w).open.map(|(s, _)| s), Some(Sub::Commit), "a click opens it, and the menu stays");
    w.git_over_key(Some("left"), "");
    w.git_over_key(Some("down"), "");
    w.git_over_key(Some("right"), "");
    assert_eq!(menu(&w).open, Some((Sub::Branch, Some(0))), "→ puts the keys on its first row");
    // Switch branch… is the branch switcher's.
    w.git_over_key(Some("enter"), "");
    assert!(w.git_over().is_none() && w.win().switcher.is_some());
}

#[test]
fn stash_asks_for_an_optional_message_in_the_field_under_the_header() {
    let mut read = read_of(view());
    read.status_mut().files.push(File {
        path: "notes.txt".into(),
        from: None,
        staged: '.',
        unstaged: 'M',
        kind: FileKind::Changed,
        index: None,
    });
    let (mut w, pane) = opened(read);
    w.open_git_menu(pane).unwrap();
    w.git_over_click(row(false, 8));
    w.git_over_click(row(true, 1));
    let field = w.changes[&pane].actions.field.clone().expect("the field is open");
    assert_eq!((field.purpose, field.text.as_str()), (FieldPurpose::Stash { new_files: true }, ""));
    assert!(w.git_field_open() && w.git_over().is_none());
    // Its keys type in it: `s` is no longer "stage the hunk".
    assert!(w.view_key(None, "s"));
    assert!(w.view_key(None, "x"));
    assert!(w.view_key(Some("backspace"), ""));
    assert!(w.paste_into_git_field("ome work\nsecond line"));
    assert_eq!(w.changes[&pane].actions.field.clone().unwrap().text, "some work");
    assert!(actions_asked(&w.take_effects()).is_empty());
    // Escape doesn't stash; Enter does.
    assert!(w.view_key(Some("escape"), ""));
    assert!(w.changes[&pane].actions.field.is_none() && actions_asked(&w.take_effects()).is_empty());
    w.open_git_menu(pane).unwrap();
    w.git_over_click(row(false, 8));
    w.git_over_click(row(true, 0));
    w.view_key(None, "wip");
    assert!(w.view_key(Some("enter"), ""));
    let save = Stash::Save { message: Some("wip".into()), new_files: false };
    assert_eq!(actions_asked(&w.take_effects()), [Action::Stash(save)]);
    assert!(w.changes[&pane].actions.field.is_none());
}

#[test]
fn rename_starts_from_the_branchs_name_and_a_bad_name_is_said_with_the_field_kept() {
    let (mut w, pane) = opened(read_of(tracking()));
    w.open_git_menu(pane).unwrap();
    w.git_over_click(row(false, 7));
    w.git_over_click(row(true, 2));
    assert_eq!(w.changes[&pane].actions.field.clone().unwrap().text, "feat");
    w.view_key(None, " x");
    w.view_key(Some("enter"), "");
    assert!(
        w.changes[&pane]
            .actions
            .outcome
            .clone()
            .is_some_and(|o| !o.ok && o.text.in_english().contains("can't be a branch name"))
    );
    assert!(w.changes[&pane].actions.field.is_some() && actions_asked(&w.take_effects()).is_empty());
    for _ in 0..2 {
        w.view_key(Some("backspace"), "");
    }
    w.view_key(None, "ure");
    w.view_key(Some("enter"), "");
    assert_eq!(actions_asked(&w.take_effects()), [Action::Branch(BranchChange::Rename("feature".into()))]);
    // A click elsewhere in the view lets the field go.
    done(&mut w, pane, Action::Branch(BranchChange::Rename("feature".into())), Ok(""));
    w.open_git_menu(pane).unwrap();
    w.git_over_click(row(false, 7));
    w.git_over_click(row(true, 2));
    w.changes_click(pane, ViewHit::Files);
    assert!(w.changes[&pane].actions.field.is_none());
}

#[test]
fn merge_picks_from_the_branches_once_listed_filtered_as_typed() {
    let (mut w, pane) = opened(read_of(tracking()));
    w.open_git_menu(pane).unwrap();
    w.git_over_click(row(false, 7));
    w.git_over_click(row(true, 4));
    assert!(picker(&w).wants_branches());
    let effects = w.take_effects();
    let asked = effects.iter().find_map(|e| match e {
        Effect::Git { pane, job: job @ GitJob::Branches { .. }, .. } => Some((*pane, job.clone())),
        _ => None,
    });
    let (for_pane, job) = asked.expect("its branches are asked for");
    assert_eq!(for_pane, Some(pane), "for the view's picker, not the branch switcher");
    let local = w.machines.local_id().clone();
    w.on_git_done(for_pane, &local, job, Ok(GitDone::Branches(Some(branches()))));
    let values: Vec<String> = picker(&w).shown().iter().map(|i| i.value.clone()).collect();
    assert_eq!(values, ["main", "old", "origin/main"]);
    assert!(w.win().switcher.is_none());
    w.git_over_key(None, "origin");
    assert!(w.paste_into_git_field("/"));
    assert_eq!(picker(&w).filter, "origin/");
    w.git_over_key(Some("enter"), "");
    assert!(w.git_over().is_none());
    assert_eq!(actions_asked(&w.take_effects()), [Action::Branch(BranchChange::Merge("origin/main".into()))]);
}

#[test]
fn a_stash_is_picked_by_a_click_and_publish_asks_which_remote_when_none_is_origin() {
    let mut read = read_of(tracking());
    let stash = |index| yori_client::git::stash::StashEntry { index, subject: "WIP".into(), age: "now".into() };
    read.facts_mut().stashes = vec![stash(0), stash(1)];
    let (mut w, pane) = opened(read);
    w.open_git_menu(pane).unwrap();
    w.git_over_click(row(false, 8));
    w.git_over_click(row(true, 4));
    assert_eq!((picker(&w).purpose, picker(&w).shown().len()), (Purpose::Apply, 2));
    w.git_over_key(Some("down"), "");
    w.git_over_key(Some("up"), "");
    w.git_over_click(Some(Hit::Pick(1)));
    assert_eq!(actions_asked(&w.take_effects()), [Action::Stash(Stash::Apply(1))]);
    // Publish, with two remotes and no origin.
    let mut read = read_of(view());
    read.facts_mut().remotes = vec!["fork".into(), "upstream".into()];
    let (mut w, pane) = opened(read);
    w.changes_click(pane, ViewHit::Actions(HeaderHit::Sync));
    assert_eq!(picker(&w).purpose, Purpose::Publish);
    w.git_over_key(Some("down"), "");
    w.git_over_key(Some("enter"), "");
    let publish = Remote::Publish { remote: "upstream".into(), branch: "feat".into() };
    assert_eq!(actions_asked(&w.take_effects()), [Action::Remote(publish)]);
    w.git_over_key(Some("escape"), "");
}

#[test]
fn a_conflicts_checkbox_stages_it_whole() {
    let mut read = read_of(tracking());
    read.conflicts_mut().push(yori_client::git::diff::FileDiff {
        path: "notes.txt".into(),
        from: None,
        change: yori_client::git::diff::Change::Modified,
        old_id: None,
        new_id: None,
        mode: None,
        binary: false,
        hunks: Vec::new(),
        whole: true,
    });
    let (mut w, pane) = opened(read);
    assert_eq!(w.changes[&pane].lists(), [List::Conflicts, List::Staged, List::Unstaged]);
    w.changes_click(pane, ViewHit::Check(List::Conflicts, "notes.txt".into()));
    let effects = w.take_effects();
    let staged = effects.iter().any(|e| {
        matches!(e, Effect::Git { job: GitJob::Write { write: Write::StageFile(paths), .. }, .. } if paths == &["notes.txt".to_string()])
    });
    assert!(staged, "{effects:?}");
    assert!(w.changes[&pane].hunk_write(List::Conflicts, "notes.txt", 0).is_err(), "no stage hunk for a conflict");
}
