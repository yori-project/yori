use super::drag_drop::{DropAction, RowBand, drag_drop_index, drag_drop_target, reorder_line_y};
use crate::model::quick_actions::Placed;

#[test]
fn drag_drop_index_handles_down_up_and_self_drops_m9() {
    let (a, b, c) = (Placed::Action("a".into()), Placed::Action("b".into()), Placed::Action("c".into()));
    let rows = vec![(a.clone(), 20.0), (b.clone(), 60.0), (c.clone(), 100.0)];
    // Dropping A on its own lower half does not move it.
    assert_eq!(drag_drop_index(&rows, &a, 35.0), None);
    // Dropping A between B (60) and C (100) lands at index 1 ([B, A, C]).
    assert_eq!(drag_drop_index(&rows, &a, 80.0), Some(1));
    // Dropping A below C (100) lands at index 2 ([B, C, A]).
    assert_eq!(drag_drop_index(&rows, &a, 120.0), Some(2));
    // Dropping C above A (20) lands at index 0 ([C, A, B]).
    assert_eq!(drag_drop_index(&rows, &c, 10.0), Some(0));
    // Dropping C between A (20) and B (60) lands at index 1 ([A, C, B]).
    assert_eq!(drag_drop_index(&rows, &c, 40.0), Some(1));
    // Dropping C on its own upper half does not move it.
    assert_eq!(drag_drop_index(&rows, &c, 85.0), None);
}

#[test]
fn drag_drop_target_distinguishes_center_group_from_edge_reorder() {
    let (a, b, c) = (Placed::Action("a".into()), Placed::Action("b".into()), Placed::Action("c".into()));
    let bands = vec![
        RowBand { placed: &a, top: 0.0, bottom: 48.0 },
        RowBand { placed: &b, top: 48.0, bottom: 96.0 },
        RowBand { placed: &c, top: 96.0, bottom: 144.0 },
    ];
    // Dragging B onto center 50% of A (12..=36) groups B onto A.
    assert_eq!(drag_drop_target(&bands, &b, false, 24.0), Some(DropAction::GroupOnto(a.clone())));
    // Dragging B onto top 25% of A (0..12) reorders B before A.
    assert_eq!(drag_drop_target(&bands, &b, false, 6.0), Some(DropAction::Reorder(0)));
    assert_eq!(reorder_line_y(&bands, &b, 0), Some(0.0));
    // Dragging B onto bottom 25% of C (132..144) reorders B after C.
    assert_eq!(drag_drop_target(&bands, &b, false, 140.0), Some(DropAction::Reorder(2)));
    assert_eq!(reorder_line_y(&bands, &b, 2), Some(144.0));
    // Dragging a group onto center of A never nests — reorders instead.
    assert_eq!(drag_drop_target(&bands, &b, true, 24.0), Some(DropAction::Reorder(0)));
}
