mod clean_up;
mod files;

use super::super::tests::{T, connected_with, terminal, with_machines};
use super::*;
use crate::model::changes::GitJob;
use crate::model::machines::Reach;
use crate::model::worktrees::clean_up::{Button, CleanUp, Stage};
use crate::model::worktrees::listing::tests::{BASE, listed, repository, worktree};
use crate::model::worktrees::{Hit, NotRemoved, WorktreesNotice};
use std::path::Path;
use std::time::{Duration, Instant};
use yori_client::git::Compare;
use yori_client::worktrees::{
    AgainstDefault, BranchOutcome, ComparedWith, DiskSize, Facts, Generation, Removal, Removed, State, Worktrees,
};
use yori_client::{Feature, TerminalId, TerminalState};

fn asks(effects: &[Effect]) -> Vec<WorktreesEffect> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Worktrees(ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
}

/// This machine, its daemon listing worktrees.
fn studio() -> (T, MachineId) {
    let w = connected_with(None, vec![], |f| matches!(f, Feature::Keep | Feature::Sessions | Feature::Worktrees));
    let local = w.machines.local_id().clone();
    (w, local)
}

/// `/h/api`'s linked worktrees: `/h/fix` with nothing to lose, and
/// `/h/draft` a commit ahead with two changes.
fn api() -> Worktrees {
    let mut draft = worktree("/h/draft", "draft");
    let against = AgainstDefault { ahead: 1, behind: 0, files_changed: 1, insertions: 2, deletions: 0 };
    draft.state = State::Read(Facts {
        last_commit_at: Some(9),
        compared_with: ComparedWith::MergeBase { branch: "main".into(), commit: BASE.into(), counts: against },
        uncommitted: 2,
    });
    listed(vec![repository("/h/api", vec![worktree("/h/fix", "fix"), draft])])
}

/// The tab open on this machine, its list answered with [`api`].
fn opened() -> (T, MachineId, PaneId) {
    let (mut w, local) = studio();
    w.run(Command::OpenWorktrees, &[]).unwrap();
    let pane = w.layout.focused().unwrap();
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local.clone() }]);
    w.on_worktrees(WorktreesNotice::Listed { machine: local.clone(), result: Ok(api()) });
    (w, local, pane)
}

fn listed_again(w: &mut T, machine: &MachineId, list: Worktrees) {
    w.on_worktrees(WorktreesNotice::Listed { machine: machine.clone(), result: Ok(list) });
}

#[test]
fn the_tab_opens_one_per_machine_named_for_it_and_asks_for_its_list() {
    let (mut w, local, pane) = opened();
    assert_eq!(w.tab_title(w.worktrees.views[&pane].tab), "box · worktrees");
    assert_eq!(w.worktrees_rows(pane).len(), 3, "the repository, then its two worktrees");
    // Opened again: the same tab, asked again.
    w.run(Command::OpenWorktrees, &["box".into()]).unwrap();
    assert_eq!(w.worktrees.views.len(), 1);
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local }]);
    w.close_pane(pane).unwrap();
    assert!(w.worktrees.views.is_empty());
}

#[test]
fn the_tab_is_never_kept_in_the_layout() {
    // A session's tab, then the worktrees tab opened and shown beside it:
    // what `layout.json` would keep is what it kept before, to the letter.
    let (mut w, local) = studio();
    w.run(Command::NewSession, &[]).unwrap();
    super::super::tests::started(&mut w);
    let kept = |w: &T| serde_json::to_value(w.saved()).unwrap();
    let mut before = kept(&w);
    w.run(Command::OpenWorktrees, &[]).unwrap();
    listed_again(&mut w, &local, api());
    let pane = w.layout.focused().unwrap();
    w.worktrees_click(pane, Hit::Row("/h/draft".into()));
    let mut after = kept(&w);
    // Only which tab is shown may differ: the worktrees tab isn't one it names.
    for saved in [&mut before, &mut after] {
        saved.as_object_mut().unwrap().remove("selected");
    }
    assert_eq!(after, before);
}

#[test]
fn it_asks_when_shown_again_and_on_focus_one_ask_at_a_time_and_never_otherwise() {
    let (mut w, local, pane) = opened();
    let list = [WorktreesEffect::List { machine: local.clone() }];
    // Turns pass: nothing is asked (never on a timer).
    w.bar_turn(Instant::now());
    w.bar_turn(Instant::now() + Duration::from_secs(600));
    assert_eq!(asks(&w.take_effects()), list, "only the sidebar icon's own first ask");
    listed_again(&mut w, &local, api());
    w.bar_turn(Instant::now() + Duration::from_secs(1200));
    assert!(asks(&w.take_effects()).is_empty());
    // The window's focus: asked once for the tab and the row together.
    w.on_focus();
    w.on_focus();
    assert_eq!(asks(&w.take_effects()), list, "one ask at a time");
    listed_again(&mut w, &local, api());
    assert_eq!(asks(&w.take_effects()), list, "the one wanted meanwhile follows");
    listed_again(&mut w, &local, api());
    // Another tab shown, then this one again.
    w.run(Command::Settings, &[]).unwrap();
    w.bar_turn(Instant::now());
    assert!(asks(&w.take_effects()).is_empty());
    w.focus(pane);
    w.bar_turn(Instant::now());
    assert_eq!(asks(&w.take_effects()), list);
}

#[test]
fn a_machines_row_has_the_worktrees_icon_only_while_it_has_a_linked_worktree_and_no_row_of_its_own() {
    let (mut w, local) = studio();
    assert_eq!(w.worktrees_count(&local), None, "nothing listed yet");
    // Reached: its row asks for the icon's count, once.
    w.bar_turn(Instant::now());
    w.bar_turn(Instant::now());
    let list = [WorktreesEffect::List { machine: local.clone() }];
    assert_eq!(asks(&w.take_effects()), list);
    listed_again(&mut w, &local, api());
    assert_eq!(w.worktrees_count(&local), Some(2));
    // The icon is on the machine's own row: nothing is listed under it.
    let (rows, _) = crate::model::sidebar::rows(&w);
    let before = rows.len();
    listed_again(&mut w, &local, listed(Vec::new()));
    assert_eq!(w.worktrees_count(&local), None, "no worktree, no icon");
    assert_eq!(crate::model::sidebar::rows(&w).0.len(), before);
    // Collapsed, its row is still there with its icon: it asks on focus as before.
    w.run(Command::CollapseMachine, &["box".into()]).unwrap();
    w.bar_turn(Instant::now());
    assert!(asks(&w.take_effects()).is_empty(), "asked once since it was reached");
    w.on_focus();
    assert_eq!(asks(&w.take_effects()), list);
}

#[test]
fn a_list_come_again_by_itself_fills_in_sizes_and_answers_no_ask() {
    let (mut w, local, pane) = opened();
    let sizes = |w: &T| w.worktrees_rows(pane).iter().filter_map(|r| r.line()).map(|l| l.size).collect::<Vec<_>>();
    assert_eq!(sizes(&w), [DiskSize::Measuring; 2]);
    let mut measured = api();
    for (worktree, size) in measured.repositories[0].worktrees.iter_mut().zip([104_000_000, 19_200_000_000]) {
        worktree.size = DiskSize::Known(size);
    }
    w.take_effects();
    w.on_worktrees(WorktreesNotice::Measured { machine: local.clone(), list: measured });
    // Biggest first now, and nothing was asked for it nor is asked after it.
    assert_eq!(sizes(&w), [DiskSize::Known(19_200_000_000), DiskSize::Known(104_000_000)]);
    assert_eq!(w.worktrees.listings[&local].measured, 1);
    assert!(asks(&w.take_effects()).is_empty());
}

#[test]
fn a_member_of_a_shared_session_sees_no_icon_and_is_told_why_without_asking() {
    // Kai-box shares a session with this home; build is this home's own.
    let (mut w, build, kai) = with_machines();
    for machine in [&build, &kai] {
        w.on_machine_reach(machine, Reach::online(Duration::from_millis(3)));
        w.on_machine_connected(machine, |_| true);
        w.on_machine_sessions(machine, vec![terminal("pair", TerminalState::Running)]);
    }
    w.take_effects();
    w.bar_turn(Instant::now());
    w.on_focus();
    let asked = asks(&w.take_effects());
    assert!(asked.iter().all(|a| matches!(a, WorktreesEffect::List { machine } if *machine != kai)), "{asked:?}");
    assert!(asked.contains(&WorktreesEffect::List { machine: build.clone() }));
    // Whatever kai-box's daemon were to say, its row has no icon.
    listed_again(&mut w, &kai, api());
    listed_again(&mut w, &build, api());
    assert_eq!(w.worktrees_count(&kai), None);
    assert_eq!(w.worktrees_count(&build), Some(2));
    w.take_effects();
    let refused = w.run(Command::OpenWorktrees, &["kai-box".into()]);
    assert_eq!(refused, Err("only an owner of kai-box lists its worktrees".into()));
    assert!(w.worktrees.views.is_empty() && asks(&w.take_effects()).is_empty());
}

#[test]
fn a_daemon_from_before_the_sizes_has_no_icon_and_the_command_says_to_update_it() {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(Duration::from_millis(3)));
    w.on_machine_connected(&build, |f| f != Feature::Worktrees);
    w.take_effects();
    w.bar_turn(Instant::now());
    w.on_focus();
    assert!(
        asks(&w.take_effects()).iter().all(|a| !matches!(a, WorktreesEffect::List { machine } if *machine == build))
    );
    assert_eq!(w.worktrees_count(&build), None);
    let refused = w.run(Command::OpenWorktrees, &["build".into()]);
    assert_eq!(refused, Err("build's Yori is too old to list worktrees: update it".into()));
}

/// Clean up opened in `pane` for `path`, the list it asks for answered
/// with `list`: the dialog as it then stands.
fn cleaning(w: &mut T, pane: PaneId, path: &str, list: Worktrees) -> CleanUp {
    let machine = w.worktrees.views[&pane].machine.clone();
    w.take_effects();
    w.worktrees_click(pane, Hit::CleanUp(path.into()));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: machine.clone() }], "it asks again");
    assert_eq!(dialog(w, pane).button(), Button::Checking, "nothing to press until the list comes");
    listed_again(w, &machine, list);
    dialog(w, pane)
}

fn dialog(w: &T, pane: PaneId) -> CleanUp {
    w.worktrees.views[&pane].clean_up.clone().expect("Clean up's dialog is open")
}

/// Remove anyway was shown long enough ago to take a press.
fn a_moment_passes(w: &mut T, pane: PaneId) {
    let dialog = w.worktrees.views.get_mut(&pane).unwrap().clean_up.as_mut().unwrap();
    if let Stage::Refused { takes_press_from, .. } = &mut dialog.stage {
        *takes_press_from = Instant::now();
    }
}

fn removed(
    machine: &MachineId,
    pane: PaneId,
    path: &str,
    result: Result<BranchOutcome, NotRemoved>,
) -> WorktreesNotice {
    let result = result.map(|branch| Removed { branch, generation: Generation::new(REMOVAL) });
    WorktreesNotice::Removed { machine: machine.clone(), pane, path: path.into(), result }
}

/// Where a test's removal comes among its daemon's lists: after [`api`],
/// the first, and before [`without`].
const REMOVAL: u64 = 2;

/// The working tree of [`api`]'s worktree at `path`, compared with what
/// its list says its daemon compared it with.
fn tree_at(path: &str) -> Compare {
    let list = api();
    let worktree = list.repositories[0].worktrees.iter().find(|t| t.path == Path::new(path)).unwrap();
    Compare::WorkingTree(worktree.facts().unwrap().compared_with.clone())
}

/// [`api`] without the worktree at `path`, read after a test's removal.
fn without(path: &str) -> Worktrees {
    let mut list = api();
    list.generation = Generation::new(REMOVAL + 1);
    list.repositories[0].worktrees.retain(|t| t.path != Path::new(path));
    list
}

#[test]
fn a_machine_forgotten_or_one_that_no_longer_lists_worktrees_says_so_in_its_open_tab() {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(Duration::from_millis(3)));
    w.on_machine_connected(&build, |_| true);
    w.on_machine_sessions(&build, Vec::new());
    w.run(Command::OpenWorktrees, &["build".into()]).unwrap();
    let pane = w.layout.focused().unwrap();
    listed_again(&mut w, &build, api());
    assert_eq!(w.worktrees_count(&build), Some(2));
    // Reached again running a Yori from before the sizes: no icon, and the
    // tab says why instead of asking.
    w.on_machine_connected(&build, |f| f != Feature::Worktrees);
    w.take_effects();
    w.on_focus();
    assert!(asks(&w.take_effects()).is_empty());
    let too_old = "build's Yori is too old to list worktrees: update it";
    assert_eq!(w.worktrees.listings[&build].problem.as_deref(), Some(too_old));
    assert_eq!(w.worktrees_count(&build), None);
    assert_eq!(w.run(Command::CleanUpWorktree, &["/h/fix".into()]), Err(too_old.into()));
    // Forgotten while its tab is open: nothing more is asked of it.
    w.on_machine_connected(&build, |_| true);
    cleaning(&mut w, pane, "/h/fix", api());
    Workspace::on_machines(&mut w, Vec::new());
    w.take_effects();
    w.on_focus();
    w.bar_turn(Instant::now());
    w.worktrees_click(pane, Hit::Remove);
    assert!(asks(&w.take_effects()).is_empty(), "nothing is asked of a machine this home forgot");
    assert_eq!(dialog(&w, pane).said(), Some("build was removed"));
    assert_eq!(w.worktrees_count(&build), None);
}
