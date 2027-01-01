use super::super::tests::{T, connected_one, live};
use super::super::{Effect, StartTerminal};
use super::*;
use crate::language::InEnglish;
use crate::model::changes::{GitDone, GitJob, Hit as ViewHit};
use crate::model::commands::Command;
use crate::model::git_menu::tests::{tracking, view};
use yori_client::git::stash::StashEntry;
use yori_client::git::{Changes, ChangesRead, Compare};

/// What a view modelled apart has read.
pub(crate) fn read_of(view: crate::model::changes::View) -> Changes {
    view.read.unwrap()
}

/// The changes read `job` asked for comes back as `read`.
fn reads(w: &mut T, pane: PaneId, read: Changes) {
    let local = w.machines.local_id().clone();
    let job = GitJob::Changes { folder: "/r".into(), compare: Compare::Uncommitted };
    w.on_git_done(Some(pane), &local, job, Ok(GitDone::Changes(ChangesRead::Repository(Box::new(read)))));
}

/// A window with the changes view of `/r` open, focused and read as `read`.
pub(crate) fn opened(read: Changes) -> (T, PaneId) {
    let (mut w, pane) = connected_one();
    live(&mut w, pane, "/r");
    w.run(Command::Git(Git::OpenChanges), &[]).unwrap();
    let view = w.layout.stored_focus().unwrap();
    reads(&mut w, view, read);
    w.take_effects();
    (w, view)
}

/// The git menu's actions among `effects`, in order.
pub(crate) fn actions_asked(effects: &[Effect]) -> Vec<Action> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Git { job: GitJob::Write { write: Write::Action(action), .. }, .. } => Some(action.clone()),
            _ => None,
        })
        .collect()
}

/// `action`, the change running in `pane`'s view, comes back.
pub(crate) fn done(w: &mut T, pane: PaneId, action: Action, result: Result<&str, &str>) {
    let local = w.machines.local_id().clone();
    let job = GitJob::Write { root: "/r".into(), write: Write::Action(action) };
    let result = result.map(|said| GitDone::Written(said.to_string())).map_err(Said::from);
    w.on_git_done(Some(pane), &local, job, result);
}

fn run(w: &mut T, command: GitCommand, args: &[&str]) -> Result<(), String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    w.run(Command::GitMenu(command), &args).in_english()
}

fn with_stashes(mut read: Changes, n: u32) -> Changes {
    read.facts_mut().stashes =
        (0..n).map(|index| StashEntry { index, subject: format!("On feat: {index}"), age: "now".into() }).collect();
    read
}

#[test]
fn a_git_command_from_a_terminals_pane_opens_its_changes_view_and_runs_there_once_read() {
    let (mut w, pane) = connected_one();
    live(&mut w, pane, "/r");
    run(&mut w, GitCommand::Fetch, &[]).unwrap();
    let view = w.layout.stored_focus().unwrap();
    assert_ne!(view, pane, "its changes view opened, focused");
    assert!(actions_asked(&w.take_effects()).is_empty(), "nothing before it has read");
    reads(&mut w, view, read_of(tracking()));
    assert_eq!(actions_asked(&w.take_effects()), [Action::Remote(Remote::Fetch)]);
    // A command the read refuses says why under the header.
    let (mut w, pane) = connected_one();
    live(&mut w, pane, "/r");
    run(&mut w, GitCommand::Pull, &[]).unwrap();
    let view = w.layout.stored_focus().unwrap();
    reads(&mut w, view, read_of(crate::model::git_menu::tests::view()));
    assert!(actions_asked(&w.take_effects()).is_empty());
    let outcome = w.changes[&view].actions.outcome.clone().unwrap();
    assert_eq!((outcome.ok, outcome.text.in_english().as_str()), (false, "feat has no upstream to pull from"));
    // `changes.*` ones never open a view.
    let (mut w, _) = connected_one();
    assert!(run(&mut w, GitCommand::Amend, &[]).unwrap_err().contains("no changes view is open"));
}

#[test]
fn a_command_is_refused_with_its_rows_reason_and_asks_git_for_nothing() {
    let (mut w, _) = opened(read_of(view()));
    assert_eq!(run(&mut w, GitCommand::Pull, &[]), Err("feat has no upstream to pull from".into()));
    assert_eq!(run(&mut w, GitCommand::Stash, &["wip"]), Err("there's nothing to stash".into()));
    assert_eq!(run(&mut w, GitCommand::StashPop, &[]), Err("there are no stashes".into()));
    assert_eq!(run(&mut w, GitCommand::Merge, &["-f"]), Err("\"-f\" can't be a branch name".into()));
    assert!(w.take_effects().is_empty());
}

#[test]
fn the_sync_button_pulls_and_its_push_follows_only_a_pull_that_worked() {
    let mut read = read_of(tracking());
    (read.status_mut().ahead, read.status_mut().behind) = (1, 2);
    let (mut w, view) = opened(read.clone());
    w.changes_click(view, ViewHit::Actions(Hit::Sync));
    assert_eq!(actions_asked(&w.take_effects()), [Action::Remote(Remote::Pull)]);
    done(&mut w, view, Action::Remote(Remote::Pull), Ok(""));
    assert_eq!(actions_asked(&w.take_effects()), [Action::Remote(Remote::Push)]);
    // A pull that fails stops it, and says git's reason with Run in a terminal.
    let (mut w, view) = opened(read);
    run(&mut w, GitCommand::Sync, &[]).unwrap();
    w.take_effects();
    done(&mut w, view, Action::Remote(Remote::Pull), Err("fatal: Not possible to fast-forward, aborting."));
    assert!(actions_asked(&w.take_effects()).is_empty());
    let outcome = w.changes[&view].actions.outcome.clone().unwrap();
    assert_eq!(outcome.terminal, Some(vec!["git".to_string(), "pull".into(), "--ff-only".into()]));
    // With no upstream it publishes to origin.
    let (mut w, view) = opened(read_of(crate::model::git_menu::tests::view()));
    w.changes_click(view, ViewHit::Actions(Hit::Sync));
    let publish = Remote::Publish { remote: "origin".into(), branch: "feat".into() };
    assert_eq!(actions_asked(&w.take_effects()), [Action::Remote(publish)]);
}

#[test]
fn run_in_a_terminal_starts_the_same_git_command_then_a_shell_in_the_views_session() {
    let (mut w, view) = opened(read_of(tracking()));
    run(&mut w, GitCommand::Fetch, &[]).unwrap();
    w.take_effects();
    w.changes_click(view, ViewHit::Actions(Hit::RunInTerminal));
    assert_eq!(
        w.changes[&view].actions.outcome.clone().unwrap().text.in_english(),
        "there's nothing to run in a terminal"
    );
    done(&mut w, view, Action::Remote(Remote::Fetch), Err("fatal: Could not read from remote repository."));
    w.take_effects();
    let place = w.changes[&view].place.clone().expect("opened from a session's pane");
    w.changes_click(view, ViewHit::Actions(Hit::RunInTerminal));
    let effects = w.take_effects();
    let started: Vec<&StartTerminal> = effects
        .iter()
        .filter_map(|e| match e {
            Effect::Start { what, .. } => Some(what),
            _ => None,
        })
        .collect();
    let [what] = started.as_slice() else { panic!("one terminal starts: {effects:?}") };
    assert_eq!(what.session, Some(place.session), "in the view's session");
    assert_eq!(what.folder.as_deref(), Some(std::path::Path::new("/r")), "in the repository's top folder");
    let command = what.command.clone().unwrap();
    assert_eq!(command[..2], ["/bin/sh", "-c"]);
    assert_eq!(command[2], r#""$@"; exec "${SHELL:-/bin/sh}""#, "the command as given, then the person's shell");
    assert_eq!(command[3..], ["sh", "git", "fetch"]);
    assert_eq!(w.changes[&view].actions.outcome, None, "the failure it ran is no longer said");
}

#[test]
fn a_stash_is_dropped_only_after_the_question_is_answered_yes() {
    let (mut w, view) = opened(with_stashes(read_of(tracking()), 2));
    run(&mut w, GitCommand::StashDrop, &["1"]).unwrap();
    let prompt = w.win().prompt.clone().expect("asked");
    assert_eq!(prompt.text.in_english(), "Drop stash@{1}? It can't be got back here.");
    assert_eq!(prompt.confirm.in_english(), "Drop stash");
    assert!(actions_asked(&w.take_effects()).is_empty(), "nothing before the answer");
    w.answer(false);
    assert!(actions_asked(&w.take_effects()).is_empty());
    run(&mut w, GitCommand::StashDrop, &["1"]).unwrap();
    w.answer(true);
    assert_eq!(actions_asked(&w.take_effects()), [Action::Stash(Stash::Drop(1))]);
    done(&mut w, view, Action::Stash(Stash::Drop(1)), Ok(""));
    w.take_effects();
    // One that isn't listed is refused, and so is a name that isn't a number.
    assert_eq!(run(&mut w, GitCommand::StashDrop, &["7"]), Err("there's no stash `7`".into()));
    assert!(run(&mut w, GitCommand::StashApply, &["latest"]).is_err());
    // With no number: apply and pop take the latest, drop asks which.
    run(&mut w, GitCommand::StashPop, &[]).unwrap();
    assert_eq!(actions_asked(&w.take_effects()), [Action::Stash(Stash::Pop(0))]);
}

#[test]
fn the_commands_arguments_are_a_message_a_name_or_a_branch() {
    let mut read = with_stashes(read_of(tracking()), 1);
    read.status_mut().files.push(yori_client::git::File {
        path: "notes.txt".into(),
        from: None,
        staged: '.',
        unstaged: 'M',
        kind: yori_client::git::FileKind::Changed,
        index: None,
    });
    let asked = |command: GitCommand, args: &[&str]| {
        let (mut w, _) = opened(read.clone());
        run(&mut w, command, args).unwrap();
        actions_asked(&w.take_effects())
    };
    let save = |message: Option<&str>, new_files| {
        Action::Stash(Stash::Save { message: message.map(str::to_string), new_files })
    };
    assert_eq!(asked(GitCommand::Stash, &["half a fix"]), [save(Some("half a fix"), false)]);
    assert_eq!(asked(GitCommand::Stash, &[]), [save(None, false)]);
    assert_eq!(asked(GitCommand::StashAll, &[" "]), [save(None, true)]);
    assert_eq!(asked(GitCommand::StashApply, &["0"]), [Action::Stash(Stash::Apply(0))]);
    assert_eq!(asked(GitCommand::RenameBranch, &["trunk"]), [Action::Branch(BranchChange::Rename("trunk".into()))]);
    assert_eq!(asked(GitCommand::DeleteBranch, &["old"]), [Action::Branch(BranchChange::Delete("old".into()))]);
    assert_eq!(asked(GitCommand::Merge, &["origin/main"]), [Action::Branch(BranchChange::Merge("origin/main".into()))]);
    assert_eq!(asked(GitCommand::Push, &[]), [Action::Remote(Remote::Push)]);
    assert_eq!(asked(GitCommand::UndoCommit, &[]), [Action::LastCommit(LastCommit::Undo)]);
    // Amend takes the message being written, else keeps the last one.
    assert_eq!(asked(GitCommand::Amend, &[]), [Action::LastCommit(LastCommit::Amend(None))]);
    let (mut w, view) = opened(read.clone());
    w.changes.get_mut(&view).unwrap().message = " reworded ".into();
    run(&mut w, GitCommand::Amend, &[]).unwrap();
    let amend = Action::LastCommit(LastCommit::Amend(Some("reworded".into())));
    assert_eq!(actions_asked(&w.take_effects()), [amend]);
}

#[test]
fn a_new_action_takes_the_last_ones_outcome_away_and_a_conflict_stops_the_commit() {
    let (mut w, view) = opened(read_of(tracking()));
    run(&mut w, GitCommand::Fetch, &[]).unwrap();
    done(&mut w, view, Action::Remote(Remote::Fetch), Ok(""));
    assert_eq!(w.changes[&view].actions.outcome.clone().unwrap().text.in_english(), "Fetched");
    reads(&mut w, view, read_of(tracking()));
    run(&mut w, GitCommand::Fetch, &[]).unwrap();
    assert_eq!(w.changes[&view].actions.outcome, None);
    // Unmerged files: the commit is refused as its button says.
    let mut read = read_of(tracking());
    read.conflicts_mut().push(read_conflict("notes.txt"));
    let (mut w, _) = opened(read);
    let refused = w.run(Command::Git(Git::Commit), &["too soon".into()]);
    assert_eq!(refused.in_english(), Err("Resolve 1 conflict first".into()));
}

fn read_conflict(path: &str) -> yori_client::git::diff::FileDiff {
    yori_client::git::diff::FileDiff {
        path: path.into(),
        from: None,
        change: yori_client::git::diff::Change::Modified,
        old_id: None,
        new_id: None,
        mode: None,
        binary: false,
        hunks: Vec::new(),
        whole: true,
    }
}
