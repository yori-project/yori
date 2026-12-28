use super::*;
use crate::model::worktrees::batch::{Action, Phase, Review};
use crate::model::worktrees::state::worktrees_json;

fn click(w: &mut T, pane: PaneId, action: Action) {
    w.worktrees_click(pane, Hit::Batch(action));
}

fn review(w: &T, pane: PaneId) -> &Review {
    w.worktrees.views[&pane].batch.review.as_ref().unwrap()
}

fn many(n: usize) -> Worktrees {
    let trees = (0..n).map(|i| worktree(&format!("/h/{i}"), &format!("task-{i}"))).collect();
    listed(vec![repository("/h/api", trees)])
}

fn removed(generation: u64) -> Result<Removed, NotRemoved> {
    Ok(Removed { generation: Generation::new(generation), branch: BranchOutcome::NotAsked })
}

fn answer(w: &mut T, result: Result<Removed, NotRemoved>) -> Removal {
    let pending = asks(&w.take_effects());
    let [WorktreesEffect::Remove { machine, pane, path, removal }] = &pending[..] else { panic!("{pending:?}") };
    w.on_worktrees(WorktreesNotice::Removed { machine: machine.clone(), pane: *pane, path: path.clone(), result });
    *removal
}

fn checking(n: usize) -> (T, MachineId, PaneId) {
    let (mut w, machine, pane) = opened();
    w.ask_worktrees(&machine).unwrap();
    listed_again(&mut w, &machine, many(n));
    w.take_effects();
    click(&mut w, pane, Action::SelectReady);
    click(&mut w, pane, Action::Review);
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: machine.clone() }]);
    (w, machine, pane)
}

#[test]
fn ten_removals_share_a_review_and_a_verification() {
    let (mut w, m, p) = checking(10);
    click(&mut w, p, Action::Confirm);
    assert!(asks(&w.take_effects()).is_empty());
    listed_again(&mut w, &m, many(10));
    w.worktrees_key(Some("enter"));
    click(&mut w, p, Action::Review);
    assert!(asks(&w.take_effects()).is_empty());
    click(&mut w, p, Action::Confirm);
    click(&mut w, p, Action::Confirm);
    for generation in 2..12 {
        assert_eq!(answer(&mut w, removed(generation)), Removal { force: false, delete_branch: false });
    }
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m.clone() }]);
    assert_eq!(review(&w, p).removed(), 0);
    assert!(worktrees_json(&w)["batch"]["result"].is_null());
    let mut end = many(0);
    end.generation = Generation::new(12);
    listed_again(&mut w, &m, end);
    assert_eq!(review(&w, p).removed(), 10);
    assert_eq!(worktrees_json(&w)["batch"]["result"], "10 of 10 removed · size unknown");
    assert_eq!(review(&w, p).phase, Phase::Done);
    assert!(asks(&w.take_effects()).is_empty());
}

#[test]
fn results_total_only_verified_removals_and_identify_missing_sizes() {
    let (mut w, m, p) = checking(5);
    let mut now = many(5);
    let trees = &mut now.repositories[0].worktrees;
    trees[0].size = DiskSize::Known(4_000_000_000);
    trees[1].size = DiskSize::Known(200_000_000);
    trees[2].size = DiskSize::Unknown;
    trees[3].size = DiskSize::Known(700_000_000);
    trees[4].size = DiskSize::Known(800_000_000);
    trees[4].locked = true;
    listed_again(&mut w, &m, now);
    click(&mut w, p, Action::Confirm);
    for generation in 2..5 {
        answer(&mut w, removed(generation));
    }
    answer(&mut w, Err(NotRemoved::Refused("busy".into())));
    let mut end = many(0);
    end.generation = Generation::new(5);
    listed_again(&mut w, &m, end);
    assert_eq!(worktrees_json(&w)["batch"]["result"], "3 of 5 removed · about 4.2 GB freed · 1 size unknown");
}

#[test]
fn changed_or_busy_items_are_skipped_and_refusals_never_force() {
    let (mut w, m, p) = checking(7);
    let mut now = many(7);
    let trees = &mut now.repositories[0].worktrees;
    trees[0].locked = true;
    trees[1].gone = true;
    trees[2].terminals.push(TerminalId::new("api"));
    trees[3].head = yori_client::worktrees::Head::Branch("different".into());
    trees[4].state = State::Unreadable { reason: "no access".into() };
    listed_again(&mut w, &m, now);
    assert_eq!(review(&w, p).pending(), 2);
    click(&mut w, p, Action::Branches);
    click(&mut w, p, Action::Confirm);
    assert_eq!(answer(&mut w, Err(NotRemoved::Refused("busy".into()))), Removal { force: false, delete_branch: true });
    assert!(!answer(&mut w, removed(3)).force);
    let mut end = many(0);
    end.generation = Generation::new(4);
    listed_again(&mut w, &m, end);
    assert_eq!(review(&w, p).removed(), 1);
}

#[test]
fn disconnect_stops_the_queue_and_an_old_list_cannot_verify_success() {
    let (mut w, m, p) = checking(3);
    listed_again(&mut w, &m, many(3));
    click(&mut w, p, Action::Confirm);
    answer(&mut w, removed(3));
    answer(&mut w, Err(NotRemoved::Unanswered("lost".into())));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m.clone() }]);
    listed_again(&mut w, &m, many(0));
    assert_eq!(review(&w, p).phase, Phase::Done);
    assert_eq!(review(&w, p).removed(), 0);
    assert_eq!(worktrees_json(&w)["batch"]["result"], "0 of 3 removed");
}

#[test]
fn failed_review_and_cancel_cannot_send_removals() {
    let (mut w, m, p) = checking(2);
    w.on_worktrees(WorktreesNotice::Listed { machine: m.clone(), result: Err("offline".into()) });
    click(&mut w, p, Action::Confirm);
    assert_eq!(review(&w, p).phase, Phase::Done);
    assert!(review(&w, p).items.iter().all(|item| item.status().in_english().contains("offline")));
    click(&mut w, p, Action::Close);
    assert!(asks(&w.take_effects()).is_empty());
    click(&mut w, p, Action::SelectReady);
    click(&mut w, p, Action::Review);
    w.worktrees_key(Some("escape"));
    listed_again(&mut w, &m, many(2));
    click(&mut w, p, Action::Confirm);
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m }]);
    assert!(w.worktrees.views[&p].batch.review.is_none());
}

#[test]
fn measurements_update_the_selection_and_preserve_paths_and_filter() {
    let (mut w, m, p) = opened();
    click(&mut w, p, Action::Ready);
    assert_eq!(w.worktrees_rows(p).len(), 2);
    w.worktrees_key(Some("down"));
    w.worktrees_key(Some("space"));
    let selected = |w: &T| w.worktrees.views[&p].batch.total();
    assert!(selected(&w).in_english().contains("unknown"));
    let mut measured = api();
    measured.repositories[0].worktrees[0].size = DiskSize::Known(12_000_000);
    measured.repositories[0].worktrees[1].size = DiskSize::Known(16_000_000);
    w.on_worktrees(WorktreesNotice::Measured { machine: m, list: measured });
    assert_eq!(selected(&w).in_english(), "12 MB");
    click(&mut w, p, Action::All);
    assert_eq!(w.worktrees_rows(p)[1].line().unwrap().name, "draft");
    assert!(w.worktrees.views[&p].batch.checked.contains_key(Path::new("/h/fix")));
    assert!(asks(&w.take_effects()).is_empty());
}

#[test]
fn an_in_flight_read_cannot_approve_and_active_work_is_skipped_mid_batch() {
    let (mut w, m, p) = opened();
    w.ask_worktrees(&m).unwrap();
    listed_again(&mut w, &m, many(2));
    w.ask_worktrees(&m).unwrap();
    click(&mut w, p, Action::SelectReady);
    click(&mut w, p, Action::Review);
    listed_again(&mut w, &m, many(2));
    assert!(matches!(review(&w, p).phase, Phase::Checking(_)));
    w.take_effects();
    listed_again(&mut w, &m, many(2));
    click(&mut w, p, Action::Confirm);
    let mut measured = many(2);
    measured.repositories[0].worktrees[1].terminals.push(TerminalId::new("new"));
    w.on_worktrees(WorktreesNotice::Measured { machine: m.clone(), list: measured });
    answer(&mut w, removed(2));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m.clone() }]);
    let mut incomplete = many(0);
    incomplete.generation = Generation::new(3);
    incomplete.cut = true;
    listed_again(&mut w, &m, incomplete);
    assert_eq!(review(&w, p).removed(), 0);
    assert!(review(&w, p).items[1].status().in_english().contains("Skipped"));
}

#[test]
fn closing_the_tab_drops_unsent_removals() {
    let (mut w, m, p) = checking(3);
    listed_again(&mut w, &m, many(3));
    click(&mut w, p, Action::Confirm);
    w.close_pane(p).unwrap();
    answer(&mut w, removed(2));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m }]);
}

#[test]
fn space_checks_a_non_ready_row_and_select_ready_adds_without_replacing_it() {
    let (mut w, m, p) = opened();
    w.worktrees_key(Some("down"));
    w.worktrees_key(Some("down"));
    w.worktrees_key(Some("space"));
    assert!(w.worktrees.views[&p].batch.checked.contains_key(Path::new("/h/draft")));
    click(&mut w, p, Action::Ready);
    click(&mut w, p, Action::SelectReady);
    assert_eq!(w.worktrees.views[&p].batch.checked.len(), 2);
    click(&mut w, p, Action::Review);
    listed_again(&mut w, &m, api());
    assert_eq!(review(&w, p).items[1].path, Path::new("/h/draft"));
    assert_eq!(review(&w, p).items[0].path, Path::new("/h/fix"));
}

#[test]
fn initial_sizes_hold_across_removal_refresh_and_ready_until_reopening() {
    let (mut w, m, p) = opened();
    let sized = |path: &str, size| {
        let mut tree = worktree(path, "topic");
        tree.size = size;
        tree
    };
    let names =
        |w: &T, p| w.worktrees_rows(p).iter().filter_map(|row| Some(row.line()?.name.clone())).collect::<Vec<_>>();
    let mut first = listed(vec![
        repository(
            "/h/foo",
            vec![
                sized("/h/a", DiskSize::Unknown),
                sized("/h/b", DiskSize::Known(1)),
                sized("/h/c", DiskSize::Known(10)),
            ],
        ),
        repository("/h/bar", vec![sized("/h/d", DiskSize::Known(8))]),
    ]);
    first.repositories[0].worktrees[2].terminals.push(TerminalId::new("active"));
    w.on_worktrees(WorktreesNotice::Measured { machine: m.clone(), list: first });
    assert_eq!(names(&w, p), ["c", "b", "a", "d"]);
    click(&mut w, p, Action::Ready);
    assert_eq!(names(&w, p), ["b", "a", "d"]);
    let next = listed(vec![
        repository("/h/bar", vec![sized("/h/d", DiskSize::Known(100))]),
        repository(
            "/h/foo",
            vec![
                sized("/h/new", DiskSize::Known(12)),
                sized("/h/a", DiskSize::Measuring),
                sized("/h/b", DiskSize::Known(1)),
            ],
        ),
    ]);
    listed_again(&mut w, &m, next.clone());
    click(&mut w, p, Action::All);
    assert_eq!(names(&w, p), ["b", "a", "new", "d"]);
    let mut settled = next;
    settled.repositories[1].worktrees[1].size = DiskSize::Known(4);
    w.on_worktrees(WorktreesNotice::Measured { machine: m.clone(), list: settled });
    assert_eq!(names(&w, p), ["b", "a", "new", "d"]);
    w.close_pane(p).unwrap();
    w.open_worktrees(&m).unwrap();
    assert_eq!(names(&w, w.layout.stored_focus().unwrap()), ["d", "new", "a", "b"]);
}

#[test]
fn mixed_results_open_an_individual_confirmation_without_removing_anything_else() {
    let (mut w, m, p) = opened();
    click(&mut w, p, Action::Toggle("/h/draft".into()));
    click(&mut w, p, Action::Ready);
    click(&mut w, p, Action::SelectReady);
    click(&mut w, p, Action::Review);
    w.take_effects();
    listed_again(&mut w, &m, api());
    assert_eq!(review(&w, p).items[1].status().in_english(), "Review individually");
    assert!(w.worktrees.views[&p].batch.next_individual(&w.worktrees.listings[&m]).is_none());
    click(&mut w, p, Action::Confirm);
    assert_eq!(answer(&mut w, removed(2)), Removal { force: false, delete_branch: false });
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m.clone() }]);
    let mut end = api();
    end.repositories[0].worktrees.remove(0);
    end.generation = Generation::new(3);
    listed_again(&mut w, &m, end);
    let next = w.worktrees.views[&p].batch.next_individual(&w.worktrees.listings[&m]).unwrap();
    click(&mut w, p, Action::Individual(next));
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m }]);
    let view = &w.worktrees.views[&p];
    assert!(view.batch.review.is_none());
    assert!(!view.batch.ready_only);
    assert!(view.batch.checked.is_empty());
    let dialog = view.clean_up.as_ref().unwrap();
    assert_eq!(dialog.lose.path, Path::new("/h/draft"));
    assert!(!dialog.lose.lines.is_empty());
    assert!(!dialog.delete_branch());
    assert_eq!(dialog.button(), Button::Checking);
}

#[test]
fn a_stale_review_next_cannot_open_a_replacement_or_another_checked_folder() {
    let (mut w, m, p) = opened();
    let mut list = api();
    let trees = &mut list.repositories[0].worktrees;
    trees[0].state = trees[1].state.clone();
    listed_again(&mut w, &m, list.clone());
    for path in ["/h/draft", "/h/fix"] {
        click(&mut w, p, Action::Toggle(path.into()));
    }
    let next = |w: &T| w.worktrees.views[&p].batch.next_individual(&w.worktrees.listings[&m]).unwrap();
    let old = next(&w);
    assert_eq!(old.path, Path::new("/h/fix"));
    list.repositories[0].worktrees[0].made_at = Some(123);
    listed_again(&mut w, &m, list);
    click(&mut w, p, Action::Individual(old.clone()));
    assert!(w.worktrees.views[&p].clean_up.is_none());
    click(&mut w, p, Action::Toggle(old.path.clone()));
    click(&mut w, p, Action::Individual(old));
    assert!(w.worktrees.views[&p].clean_up.is_none());
    let first = next(&w);
    click(&mut w, p, Action::Individual(first));
    assert!(w.worktrees.views[&p].clean_up.is_some());
    w.worktrees_click(p, Hit::Cancel);
    let second = next(&w);
    assert_eq!(second.path, Path::new("/h/draft"));
    w.on_worktrees(WorktreesNotice::Listed { machine: m.clone(), result: Err("offline".into()) });
    click(&mut w, p, Action::Individual(second));
    assert!(w.worktrees.views[&p].clean_up.is_none());
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m }]);
}

#[test]
fn done_keeps_only_individual_choices_and_never_retries_a_refused_request() {
    let (mut w, m, p) = opened();
    let mut list = api();
    let trees = &mut list.repositories[0].worktrees;
    for reason in ["locked", "gone", "active", "unreadable"] {
        let mut tree = worktree(&format!("/h/{reason}"), reason);
        match reason {
            "locked" => tree.locked = true,
            "gone" => tree.gone = true,
            "active" => tree.terminals.push(TerminalId::new("api")),
            _ => tree.state = State::Unreadable { reason: "no access".into() },
        }
        trees.push(tree);
    }
    listed_again(&mut w, &m, list.clone());
    for tree in &list.repositories[0].worktrees {
        click(&mut w, p, Action::Toggle(tree.path.clone()));
    }
    click(&mut w, p, Action::Review);
    w.take_effects();
    listed_again(&mut w, &m, list.clone());
    let batch = review(&w, p);
    assert_eq!(batch.pending(), 1);
    assert!(batch.summary().in_english().ends_with("1 to review individually · 4 skipped"));
    click(&mut w, p, Action::Confirm);
    assert!(!answer(&mut w, Err(NotRemoved::Refused("busy".into()))).force);
    assert_eq!(asks(&w.take_effects()), [WorktreesEffect::List { machine: m.clone() }]);
    listed_again(&mut w, &m, list);
    click(&mut w, p, Action::Close);
    let batch = &w.worktrees.views[&p].batch;
    assert_eq!(batch.checked.len(), 1);
    assert_eq!(batch.next_individual(&w.worktrees.listings[&m]).unwrap().path, Path::new("/h/draft"));
    assert!(asks(&w.take_effects()).is_empty());
}
