use super::*;
use crate::model::workspace::tests::connected_one;

#[test]
fn echo_completion_does_not_turn_a_selected_split_into_a_fork() {
    let (mut workspace, pane) = connected_one();
    workspace.echo_preview(None);
    workspace.open_pane_menu(pane, (10.0, 10.0), None);
    select(&mut workspace, PaneMenuAction::SplitDown);
    workspace.take_effects();
    workspace.echo_finished();
    assert_eq!(workspace.pane_menu_pick(None), Some(PaneMenuAction::SplitDown));
    assert!(workspace.take_effects().is_empty());
    assert_eq!(workspace.layout.tabs().len(), 1);
}

#[test]
fn a_disappeared_selected_action_does_not_pick_its_replacement() {
    let (mut workspace, pane) = connected_one();
    workspace.echo_preview(None);
    workspace.open_pane_menu(pane, (10.0, 10.0), None);
    select(&mut workspace, PaneMenuAction::StopEcho);
    workspace.echo_finished();
    assert_eq!(workspace.pane_menu_pick(None), None);
    assert!(workspace.win().pane_menu.is_some());
}

fn select(workspace: &mut Workspace, action: PaneMenuAction) {
    let row = workspace.pane_menu_items().iter().position(|item| item.action == action).unwrap();
    for _ in 0..workspace.pane_menu_items().len() {
        workspace.pane_menu_step(1);
        if workspace.pane_menu_json()["selected"] == row {
            return;
        }
    }
    panic!("action was not selectable");
}

#[test]
fn drawn_actions_keep_their_identity_when_echo_finishes_before_a_click() {
    let (mut workspace, pane) = connected_one();
    workspace.echo_preview(None);
    workspace.open_pane_menu(pane, (10.0, 10.0), None);
    let drawn = workspace.pane_menu_items();
    let menu = workspace.win().pane_menu.as_ref().unwrap();
    let capture = |action| {
        let index = drawn.iter().position(|item| item.action == action).unwrap();
        menu.selection(index, &drawn[index])
    };
    let split = capture(PaneMenuAction::SplitDown);
    let stop = capture(PaneMenuAction::StopEcho);
    workspace.echo_finished();
    let current = workspace.pane_menu_items();
    assert_eq!(stop.index(&current), None);
    assert_eq!(workspace.pane_menu_pick(split.index(&current)), Some(PaneMenuAction::SplitDown));
    assert!(workspace.take_effects().is_empty());
    assert_eq!(workspace.layout.tabs().len(), 1);
}
