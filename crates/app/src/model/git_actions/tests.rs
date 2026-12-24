use super::*;
use crate::language::InEnglish as _;
use crate::model::changes::GitJob;
use crate::model::git_menu::tests::{tracking, view};

fn written(v: &mut View, action: Action, result: Result<&str, &str>) {
    v.writing = Some(Write::Action(action).into());
    v.on_written(result.map(|said| Made::from_git(said.into())).map_err(Said::from));
}

fn counts(v: &mut View, ahead: u32, behind: u32) {
    let st = v.read.as_mut().unwrap().status_mut();
    (st.ahead, st.behind) = (ahead, behind);
}

#[test]
fn the_sync_button_pulls_when_behind_then_pushes_when_ahead_else_fetches() {
    let mut v = tracking();
    let steps = |v: &View| sync(v).map(|s| (s.label.in_english(), s.steps, s.reason)).unwrap();
    assert_eq!(steps(&v), ("↓0 ↑0".into(), vec![SyncStep::Fetch], None));
    counts(&mut v, 2, 0);
    assert_eq!(steps(&v), ("↓0 ↑2".into(), vec![SyncStep::Push], None));
    counts(&mut v, 0, 3);
    assert_eq!(steps(&v), ("↓3 ↑0".into(), vec![SyncStep::Pull], None));
    counts(&mut v, 2, 3);
    assert_eq!(steps(&v), ("↓3 ↑2".into(), vec![SyncStep::Pull, SyncStep::Push], None));
    assert_eq!(SyncStep::Pull.word(), "pull");
}

#[test]
fn with_no_upstream_it_publishes_and_says_what_runs_while_it_runs() {
    let mut v = view();
    let s = sync(&v).unwrap();
    assert_eq!(
        (s.label.in_english().as_str(), s.steps.as_slice(), &s.reason),
        ("Publish branch", &[SyncStep::Publish][..], &None)
    );
    v.read.as_mut().unwrap().facts_mut().remotes.clear();
    assert_eq!(sync(&v).unwrap().reason.in_english().as_deref(), Some("no remote to push to"));
    // While a pull runs: "Pulling…", and a click does nothing.
    let mut v = tracking();
    for (running, label) in [
        (Remote::Pull, "Pulling…"),
        (Remote::Push, "Pushing…"),
        (Remote::Fetch, "Fetching…"),
        (Remote::Publish { remote: "origin".into(), branch: "feat".into() }, "Publishing…"),
    ] {
        v.writing = Some(Write::Action(Action::Remote(running)).into());
        let s = sync(&v).unwrap();
        assert_eq!(
            (s.label.in_english().as_str(), s.steps.len(), s.reason.clone().in_english().as_deref()),
            (label, 0, Some("git is still running"))
        );
    }
    // Detached, or not read yet: no button.
    v.writing = None;
    v.read.as_mut().unwrap().status_mut().branch = None;
    assert_eq!(sync(&v), None);
}

#[test]
fn publish_goes_to_origin_else_the_only_remote_else_asks() {
    let remotes = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(publish_to(&remotes(&[])), None);
    assert_eq!(publish_to(&remotes(&["fork"])), Some(PublishTo::Remote("fork".into())));
    assert_eq!(publish_to(&remotes(&["fork", "origin"])), Some(PublishTo::Remote("origin".into())));
    assert_eq!(publish_to(&remotes(&["fork", "upstream"])), Some(PublishTo::Pick));
}

#[test]
fn a_failure_of_a_remote_action_or_a_merge_offers_run_in_a_terminal_and_others_dont() {
    let mut v = tracking();
    written(&mut v, Action::Remote(Remote::Push), Err("fatal: could not read from remote"));
    let o = v.actions.outcome.clone().unwrap();
    assert_eq!((o.ok, o.text.in_english().as_str()), (false, "fatal: could not read from remote"));
    assert_eq!(o.terminal, Some(vec!["git".to_string(), "push".to_string()]));
    assert_eq!(v.said, None, "said under the header, not at the foot too");
    written(&mut v, Action::Branch(BranchChange::Merge("main".into())), Err("merging main conflicts in 3 files"));
    let argv = v.actions.outcome.clone().unwrap().terminal.unwrap();
    assert_eq!(argv, ["git", "merge", "--no-edit", "main"]);
    written(&mut v, Action::Stash(Stash::Pop(0)), Err("stash@{0} applied with conflicts in 2 files"));
    assert_eq!(v.actions.outcome.clone().unwrap().terminal, None);
    written(&mut v, Action::Branch(BranchChange::Delete("old".into())), Err("error: not fully merged"));
    assert_eq!(v.actions.outcome.clone().unwrap().terminal, None);
}

#[test]
fn each_action_that_worked_says_what_it_did() {
    let mut v = tracking();
    let mut said = |action: Action, git: &str| {
        written(&mut v, action, Ok(git));
        let o = v.actions.outcome.clone().unwrap();
        assert!(o.ok && o.terminal.is_none());
        o.text.in_english()
    };
    assert_eq!(said(Action::Remote(Remote::Pull), ""), "Pulled");
    assert_eq!(said(Action::Remote(Remote::Push), ""), "Pushed");
    assert_eq!(said(Action::Remote(Remote::Fetch), ""), "Fetched");
    let publish = Remote::Publish { remote: "origin".into(), branch: "feat".into() };
    assert_eq!(said(Action::Remote(publish), ""), "Published feat to origin");
    assert_eq!(said(Action::Stash(Stash::Save { message: None, new_files: true }), ""), "Stashed");
    assert_eq!(said(Action::Stash(Stash::Apply(1)), ""), "Applied stash@{1}");
    assert_eq!(said(Action::Stash(Stash::Pop(0)), ""), "Popped stash@{0}");
    assert_eq!(said(Action::Stash(Stash::Drop(2)), ""), "Dropped stash@{2}");
    assert_eq!(said(Action::Branch(BranchChange::Rename("trunk".into())), ""), "Renamed to trunk");
    assert_eq!(said(Action::Branch(BranchChange::Delete("old".into())), ""), "Deleted old");
    assert_eq!(said(Action::Branch(BranchChange::Merge("main".into())), ""), "Merged main");
    let nothing = said(Action::Branch(BranchChange::Merge("main".into())), "already up to date");
    assert_eq!(nothing, "Already up to date with main", "a merge with nothing to merge says so");
    assert_eq!(said(Action::LastCommit(LastCommit::Amend(None)), "3f2a9c1"), "Amended 3f2a9c1");
    assert_eq!(said(Action::LastCommit(LastCommit::Amend(None)), ""), "Amended");
}

#[test]
fn an_undone_commits_message_goes_back_in_the_field_and_an_amend_clears_it() {
    let mut v = tracking();
    written(&mut v, Action::LastCommit(LastCommit::Undo), Ok("fix: the strip\n\nwhy it broke"));
    assert_eq!(v.message, "fix: the strip\n\nwhy it broke");
    assert!(v.actions.outcome.clone().unwrap().text.in_english().starts_with("Undid the last commit"));
    v.editing = true;
    written(&mut v, Action::LastCommit(LastCommit::Amend(Some("reworded".into()))), Ok("9c1d0e8"));
    assert!(v.message.is_empty() && !v.editing);
    // A refused undo leaves the message being written alone.
    v.message = "half written".into();
    written(&mut v, Action::LastCommit(LastCommit::Undo), Err("3f2a9c1 is on origin/feat"));
    assert_eq!(v.message, "half written");
}

#[test]
fn the_sync_buttons_push_follows_its_pull_only_if_the_pull_worked() {
    let push = GitJob::Write { root: "/r".into(), write: Write::Action(Action::Remote(Remote::Push)) };
    let mut v = tracking();
    v.actions.push_follows = true;
    v.writing = Some(Write::Action(Action::Remote(Remote::Pull)).into());
    let jobs = v.on_written(Ok(Made::Whole));
    assert_eq!(jobs.first(), Some(&push), "the push runs next, before the read");
    assert!(!v.actions.push_follows && v.busy());
    // A failed pull stops it.
    let mut v = tracking();
    v.actions.push_follows = true;
    v.writing = Some(Write::Action(Action::Remote(Remote::Pull)).into());
    let jobs = v.on_written(Err("fatal: Not possible to fast-forward, aborting.".into()));
    assert!(!jobs.contains(&push) && !v.busy() && !v.actions.push_follows);
    // A pull from the menu is followed by nothing.
    let mut v = tracking();
    v.writing = Some(Write::Action(Action::Remote(Remote::Pull)).into());
    assert!(!v.on_written(Ok(Made::Whole)).contains(&push));
}

#[test]
fn the_field_takes_a_stashs_optional_message_or_a_branchs_new_name() {
    let mut f = Field { purpose: FieldPurpose::Stash { new_files: true }, text: String::new() };
    assert_eq!(f.action(), Ok(Action::Stash(Stash::Save { message: None, new_files: true })));
    f.type_text("half a fix\u{7}");
    assert_eq!(f.action(), Ok(Action::Stash(Stash::Save { message: Some("half a fix".into()), new_files: true })));
    f.type_text(&"x".repeat(2 * FIELD));
    assert_eq!(f.text.chars().count(), FIELD);
    let mut rename = Field { purpose: FieldPurpose::Rename, text: "  ".into() };
    assert_eq!(rename.action().in_english(), Err("a branch needs a name".into()));
    rename.text = "-f".into();
    assert!(rename.action().is_err());
    rename.text = "trunk".into();
    assert_eq!(rename.action(), Ok(Action::Branch(BranchChange::Rename("trunk".into()))));
    assert_eq!((FieldPurpose::Rename.word(), FieldPurpose::Stash { new_files: false }.word()), ("rename", "stash"));
    assert_eq!(FieldPurpose::Stash { new_files: true }.hint().in_english(), "Stash message (optional)");
}
