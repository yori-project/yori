use super::input::drag_drop_index;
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
