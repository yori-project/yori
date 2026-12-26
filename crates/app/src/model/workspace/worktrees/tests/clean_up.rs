//! Clean up in a worktrees tab: its dialog, what it asks of the machine
//! and what it says of the answers.

use super::*;
use crate::language::InEnglish as _;

#[test]
fn the_keys_move_show_and_open_clean_up_and_a_main_checkout_is_never_offered() {
    let (mut w, local, pane) = opened();
    let selected = |w: &T| w.worktrees.views[&pane].selected.clone().map(|p| p.display().to_string());
    assert!(w.worktrees_key(Some("down")));
    assert_eq!(selected(&w).as_deref(), Some("/h/fix"), "the first card: the main checkout has none");
    // The repository's own folder is no worktree the machine lists: the
    // command says so, with no dialog and nothing asked.
    w.take_effects();
    let by_command = w.run(Command::CleanUpWorktree, &["/h/api".into()]);
    assert_eq!(by_command.in_english(), Err("/h/api isn't a worktree box lists".into()));
    assert!(w.worktrees.views[&pane].clean_up.is_none() && asks(&w.take_effects()).is_empty());
    // Down to the next; Enter shows its files: its tree and
    // its changes against the merge base are read.
    w.worktrees_key(Some("down"));
    assert_eq!(selected(&w).as_deref(), Some("/h/draft"));
    w.take_effects();
    w.worktrees_key(Some("enter"));
    let effects = w.take_effects();
    let read = GitJob::Changes { folder: "/h/draft".into(), compare: tree_at("/h/draft") };
    assert!(effects.contains(&Effect::Git { pane: Some(pane), machine: local.clone(), job: read }), "{effects:?}");
    assert!(effects.contains(&Effect::ListFolder {
        machine: local.clone(),
        path: "/h/draft".into(),
        asker: crate::model::files::Asker::Worktrees(pane)
    }));
    assert_eq!(w.worktrees.views[&pane].detail.as_ref().map(|d| d.path()), Some(Path::new("/h/draft")));
    // Delete opens Clean up, which asks for the list again and removes
    // nothing: while it checks, Enter does nothing at all.
    w.worktrees_key(Some("delete"));
    assert_eq!(dialog(&w, pane).question().in_english(), "Remove draft?");
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local.clone() }]);
    w.worktrees_key(Some("enter"));
    assert_eq!(dialog(&w, pane).button(), Button::Checking);
    // Listed: Remove isn't the default, so Enter cancels, removing nothing.
    listed_again(&mut w, &local, api());
    w.worktrees_key(Some("enter"));
    assert!(w.worktrees.views[&pane].clean_up.is_none() && asks(&w.take_effects()).is_empty());
}

#[test]
fn clean_up_says_what_would_go_from_a_list_asked_for_as_it_opens() {
    // Listed clean; an agent has written there since, the window never
    // losing the focus.
    let (mut w, local, pane) = opened();
    w.take_effects();
    w.worktrees_click(pane, Hit::CleanUp("/h/fix".into()));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local.clone() }]);
    // Until that list comes nothing can be removed, by click or by Enter.
    w.worktrees_click(pane, Hit::Remove);
    w.worktrees_key(Some("enter"));
    assert!(asks(&w.take_effects()).is_empty());
    assert_eq!((dialog(&w, pane).button(), dialog(&w, pane).remove_is_default()), (Button::Checking, false));
    let mut now = api();
    let against = AgainstDefault { ahead: 0, behind: 0, files_changed: 3, insertions: 40, deletions: 0 };
    now.repositories[0].worktrees[0].state = State::Read(Facts {
        last_commit_at: Some(0),
        compared_with: ComparedWith::MergeBase { branch: "main".into(), commit: BASE.into(), counts: against },
        uncommitted: 3,
    });
    listed_again(&mut w, &local, now);
    let d = dialog(&w, pane);
    assert_eq!(d.lose.lines.in_english(), ["3 uncommitted changes would be lost"]);
    assert_eq!((d.button(), d.remove_is_default(), d.delete_branch()), (Button::Remove, false, false));
    // A list that comes while it is open says it again.
    listed_again(&mut w, &local, api());
    assert!(dialog(&w, pane).lose.lines.is_empty() && dialog(&w, pane).remove_is_default());
    // A worktree gone meanwhile closes it.
    listed_again(&mut w, &local, without("/h/fix"));
    assert!(w.worktrees.views[&pane].clean_up.is_none());
}

#[test]
fn clean_up_forces_only_on_a_separate_click_after_gits_refusal_and_says_it_went_once_a_list_shows_it() {
    let (mut w, local, pane) = opened();
    let d = cleaning(&mut w, pane, "/h/draft", api());
    assert_eq!(
        d.lose.lines.in_english(),
        ["2 uncommitted changes would be lost", "1 commit isn't on main: the branch keeps it"]
    );
    w.worktrees_click(pane, Hit::Remove);
    let plain = Removal { force: false, delete_branch: false };
    let remove = |removal| WorktreesEffect::Remove { machine: local.clone(), pane, path: "/h/draft".into(), removal };
    assert_eq!(asks(&w.take_effects()), [remove(plain)], "the first click never forces");
    w.worktrees_click(pane, Hit::Remove);
    w.worktrees_click(pane, Hit::Cancel);
    assert!(asks(&w.take_effects()).is_empty(), "it stays while its removal runs");
    assert!(dialog(&w, pane).is_removing());
    // Git refuses: its words show, the list is asked for again, and
    // nothing is offered until it has said again what would go.
    let why = "'/h/draft' contains submodules, use --force to delete it";
    w.on_worktrees(removed(&local, pane, "/h/draft", Err(NotRemoved::Refused(why.into()))));
    assert_eq!(
        (dialog(&w, pane).button(), dialog(&w, pane).said().in_english().as_deref()),
        (Button::Checking, Some(why))
    );
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local.clone() }], "read after it");
    w.worktrees_click(pane, Hit::Remove);
    assert!(asks(&w.take_effects()).is_empty(), "no force before the lines are shown again");
    // More was written there meanwhile: the dialog names it before it
    // offers Remove anyway.
    let mut now = api();
    let against = AgainstDefault { ahead: 1, behind: 0, files_changed: 4, insertions: 9, deletions: 0 };
    now.repositories[0].worktrees[1].state = State::Read(Facts {
        last_commit_at: Some(9),
        compared_with: ComparedWith::MergeBase { branch: "main".into(), commit: BASE.into(), counts: against },
        uncommitted: 7,
    });
    listed_again(&mut w, &local, now);
    let d = dialog(&w, pane);
    assert_eq!((d.button(), d.said().in_english().as_deref()), (Button::RemoveAnyway, Some(why)));
    assert_eq!(d.lose.lines[0].in_english(), "7 uncommitted changes would be lost");
    assert!(w.worktrees.views[&pane].said.is_none());
    // The second press of a double-click on Remove, landing on Remove
    // anyway as it appears, forces nothing.
    w.worktrees_click(pane, Hit::Remove);
    assert!(asks(&w.take_effects()).is_empty(), "not a separate click");
    assert_eq!(dialog(&w, pane).button(), Button::RemoveAnyway);
    // A separate click forces.
    a_moment_passes(&mut w, pane);
    w.worktrees_click(pane, Hit::Remove);
    assert_eq!(asks(&w.take_effects()), [remove(Removal { force: true, delete_branch: false })]);
    w.on_worktrees(removed(&local, pane, "/h/draft", Ok(BranchOutcome::NotAsked)));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local.clone() }]);
    assert!(w.worktrees.views[&pane].said.is_none(), "nothing is said before the list shows it gone");
    listed_again(&mut w, &local, without("/h/draft"));
    assert_eq!(w.worktrees.views[&pane].said.as_ref().in_english().as_deref(), Some("Removed draft."));
    assert!(w.worktrees.views[&pane].clean_up.is_none());
    assert_eq!(w.worktrees_count(&local), Some(1));
}

#[test]
fn a_list_asked_for_before_the_removal_was_answered_doesnt_say_how_it_went() {
    let (mut w, local, pane) = opened();
    cleaning(&mut w, pane, "/h/fix", api());
    w.worktrees_click(pane, Hit::Remove);
    // The window gains focus meanwhile: a list is asked for.
    w.on_focus();
    w.take_effects();
    let gone = Ok(BranchOutcome::Deleted { branch: "fix".into() });
    w.on_worktrees(removed(&local, pane, "/h/fix", gone));
    assert!(asks(&w.take_effects()).is_empty(), "one ask at a time: the next follows the one under way");
    // That list, asked before the removal, still has the worktree.
    listed_again(&mut w, &local, api());
    assert!(w.worktrees.views[&pane].said.is_none() && dialog(&w, pane).is_removing(), "nothing settled");
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local.clone() }]);
    listed_again(&mut w, &local, without("/h/fix"));
    assert_eq!(
        w.worktrees.views[&pane].said.as_ref().in_english().as_deref(),
        Some("Removed fix. Deleted branch fix.")
    );
}

#[test]
fn a_removal_is_settled_by_a_list_its_daemon_read_after_it_whenever_each_arrives() {
    let (mut w, local, pane) = opened();
    cleaning(&mut w, pane, "/h/fix", api());
    w.worktrees_click(pane, Hit::Remove);
    w.take_effects();
    w.on_worktrees(removed(&local, pane, "/h/fix", Ok(BranchOutcome::NotAsked)));
    // The answer to the ask made after the removal was answered, but a
    // list the daemon read before it (it says so): it settles nothing,
    // without the worktree or with it.
    let mut before = without("/h/fix");
    before.generation = Generation::new(REMOVAL - 1);
    listed_again(&mut w, &local, before);
    assert!(w.worktrees.views[&pane].said.is_none() && dialog(&w, pane).is_removing(), "read before the removal");
    listed_again(&mut w, &local, without("/h/fix"));
    assert_eq!(w.worktrees.views[&pane].said.as_ref().in_english().as_deref(), Some("Removed fix."));
    // A list read after the removal that came before its answer did:
    // said as the answer comes.
    cleaning(&mut w, pane, "/h/draft", without("/h/fix"));
    w.worktrees_click(pane, Hit::Remove);
    w.on_focus();
    let mut after = without("/h/fix");
    after.repositories[0].worktrees.retain(|t| t.path != Path::new("/h/draft"));
    listed_again(&mut w, &local, after);
    assert!(dialog(&w, pane).is_removing(), "its removal isn't answered yet");
    w.on_worktrees(removed(&local, pane, "/h/draft", Ok(BranchOutcome::NotAsked)));
    assert_eq!(w.worktrees.views[&pane].said.as_ref().in_english().as_deref(), Some("Removed draft."));
    assert!(w.worktrees.views[&pane].clean_up.is_none());
}

#[test]
fn a_worktree_with_nothing_to_lose_has_remove_as_the_default_and_its_branch_ticked() {
    let (mut w, local, pane) = opened();
    let d = cleaning(&mut w, pane, "/h/fix", api());
    assert!(d.remove_is_default() && d.delete_branch() && d.lose.lines.is_empty());
    // Unticked, then Enter: removed without its branch.
    w.worktrees_click(pane, Hit::DeleteBranch);
    w.worktrees_key(Some("enter"));
    let removal = Removal { force: false, delete_branch: false };
    assert_eq!(
        asks(&w.take_effects()),
        [WorktreesEffect::Remove { machine: local, pane, path: "/h/fix".into(), removal }]
    );
}

#[test]
fn the_dialog_names_the_terminals_working_there_as_the_branch_switcher_does() {
    let (mut w, local, pane) = opened();
    Workspace::on_sessions(
        &mut w,
        vec![terminal("web", TerminalState::Running), terminal("docs", TerminalState::Running)],
    );
    let mut list = api();
    list.repositories[0].worktrees[0].terminals = vec![TerminalId::new("web"), TerminalId::new("docs")];
    listed_again(&mut w, &local, list.clone());
    let fix = w.worktrees_rows(pane).iter().filter_map(|r| r.line()).find(|l| l.name == "fix").cloned().unwrap();
    let places: Vec<String> = fix.terminals.iter().map(|id| w.terminal_place(&local, id).in_english()).collect();
    assert_eq!(places, ["web · box", "docs · box"]);
    let d = cleaning(&mut w, pane, "/h/fix", list);
    assert_eq!(d.lose.lines.in_english(), ["A terminal in web · box and 1 more work here."]);
    assert_eq!(d.button(), Button::Remove, "removal stays offered");
}

#[test]
fn a_machine_that_cant_be_asked_says_so_in_the_dialog_and_offers_no_force() {
    let (mut w, local, pane) = opened();
    cleaning(&mut w, pane, "/h/draft", api());
    w.worktrees_click(pane, Hit::Remove);
    w.take_effects();
    let unanswered = Err(NotRemoved::Unanswered("that machine isn't connected".into()));
    w.on_worktrees(removed(&local, pane, "/h/draft", unanswered));
    let d = dialog(&w, pane);
    assert_eq!((d.button(), d.said().in_english().as_deref()), (Button::Remove, Some("that machine isn't connected")));
    assert!(asks(&w.take_effects()).is_empty());
    // Disconnected by the time Remove is pressed: nothing is sent, the
    // dialog says why, and still offers no force.
    w.on_unavailable("the daemon went away".into());
    w.worktrees_click(pane, Hit::Remove);
    assert!(asks(&w.take_effects()).is_empty());
    let d = dialog(&w, pane);
    assert_eq!((d.button(), d.said().in_english().as_deref()), (Button::Remove, Some("not connected to the daemon")));
}

#[test]
fn another_clean_up_waits_for_the_removal_under_way_and_a_tab_closed_meanwhile_still_lists_again() {
    let (mut w, local, pane) = opened();
    cleaning(&mut w, pane, "/h/fix", api());
    w.worktrees_click(pane, Hit::Remove);
    w.take_effects();
    // Another worktree's dialog would lose this one's answer: refused.
    let other = w.run(Command::CleanUpWorktree, &["/h/draft".into()]);
    assert_eq!(other.in_english(), Err("fix is still being removed: wait for it".into()));
    assert_eq!(dialog(&w, pane).lose.path, Path::new("/h/fix"));
    assert!(asks(&w.take_effects()).is_empty());
    // The tab closed before the answer: the list is still asked for, so
    // the sidebar's row counts right.
    w.close_pane(pane).unwrap();
    w.take_effects();
    w.on_worktrees(removed(&local, pane, "/h/fix", Ok(BranchOutcome::NotAsked)));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: local.clone() }]);
    listed_again(&mut w, &local, without("/h/fix"));
    assert_eq!(w.worktrees_count(&local), Some(1));
}
