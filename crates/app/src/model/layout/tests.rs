use super::*;

fn p(n: u64) -> PaneId {
    PaneId(n)
}

#[test]
fn splitting_right_puts_the_new_pane_beside_with_the_gap_between() {
    let mut root = Node::Pane(p(1));
    assert!(root.split(p(1), Axis::Right, p(2)));
    let rects = root.rects(Rect::new(0.0, 0.0, 806.0, 400.0), 6.0);
    assert_eq!(rects, vec![(p(1), Rect::new(0.0, 0.0, 400.0, 400.0)), (p(2), Rect::new(406.0, 0.0, 400.0, 400.0))]);
    let dividers = root.dividers(Rect::new(0.0, 0.0, 806.0, 400.0), 6.0);
    assert_eq!(dividers.len(), 1);
    assert_eq!(dividers[0].rect, Rect::new(400.0, 0.0, 6.0, 400.0));
}

#[test]
fn reading_order_goes_left_to_right_then_top_to_bottom() {
    // [1 | [2 / 3]]
    let mut root = Node::Pane(p(1));
    root.split(p(1), Axis::Right, p(2));
    root.split(p(2), Axis::Down, p(3));
    let rects = root.rects(Rect::new(0.0, 0.0, 800.0, 600.0), 6.0);
    assert_eq!(reading_order(&rects), vec![p(1), p(2), p(3)]);
    // [[1 / 2] | 3]: the top row first (1, 3), then 2.
    let mut root = Node::Pane(p(1));
    root.split(p(1), Axis::Right, p(3));
    root.split(p(1), Axis::Down, p(2));
    let rects = root.rects(Rect::new(0.0, 0.0, 800.0, 600.0), 6.0);
    assert_eq!(reading_order(&rects), vec![p(1), p(3), p(2)]);
}

#[test]
fn removing_a_pane_lets_its_sibling_take_the_place() {
    let mut root = Node::Pane(p(1));
    root.split(p(1), Axis::Right, p(2));
    root.split(p(2), Axis::Down, p(3));
    let root = root.remove(p(2)).unwrap();
    assert_eq!(root.panes(), vec![p(1), p(3)]);
    let root = root.remove(p(1)).unwrap();
    assert_eq!(root, Node::Pane(p(3)));
    assert_eq!(root.remove(p(3)), None);
}

#[test]
fn closing_the_last_pane_closes_the_tab_and_shows_a_neighbour() {
    let mut layout = Layout::new();
    let a = layout.new_pane_id();
    let b = layout.new_pane_id();
    let first = layout.add_tab(Node::Pane(a), a);
    let second = layout.add_tab(Node::Pane(b), b);
    assert_eq!(layout.active().map(|t| t.id), Some(second));
    assert_eq!(layout.remove(b), Some(true));
    assert_eq!(layout.active().map(|t| t.id), Some(first));
    assert_eq!(layout.remove(a), Some(true));
    assert!(layout.active().is_none());
    assert_eq!(layout.remove(a), None);
}

#[test]
fn closing_a_focused_pane_focuses_its_neighbour() {
    let mut layout = Layout::new();
    let a = layout.new_pane_id();
    layout.add_tab(Node::Pane(a), a);
    let b = layout.new_pane_id();
    let c = layout.new_pane_id();
    assert!(layout.split(a, Axis::Right, b));
    assert!(layout.split(b, Axis::Down, c));
    assert_eq!(layout.stored_focus(), Some(c));
    assert_eq!(layout.remove(c), Some(false));
    assert_eq!(layout.stored_focus(), Some(b));
}

#[test]
fn tabs_step_and_wrap_and_move() {
    let mut layout = Layout::new();
    let ids: Vec<TabId> = (0..3)
        .map(|_| {
            let p = layout.new_pane_id();
            layout.add_tab(Node::Pane(p), p)
        })
        .collect();
    assert_eq!(layout.active_index(), Some(2));
    assert!(layout.step_tab(1));
    assert_eq!(layout.active_index(), Some(0));
    assert!(layout.step_tab(-1));
    assert_eq!(layout.active_index(), Some(2));
    assert!(layout.move_tab(2, 0));
    assert_eq!(layout.tabs()[0].id, ids[2]);
    assert_eq!(layout.active_index(), Some(0));
}

#[test]
fn a_ratio_is_kept_within_bounds() {
    let mut layout = Layout::new();
    let a = layout.new_pane_id();
    let tab = layout.add_tab(Node::Pane(a), a);
    let b = layout.new_pane_id();
    layout.split(a, Axis::Right, b);
    assert!(layout.set_ratio(tab, &[], 2.0));
    assert_eq!(layout.ratio(tab, &[]), Some(0.95));
    assert!(!layout.set_ratio(tab, &[false], 0.5));
}

#[test]
fn ids_read_back() {
    assert_eq!(PaneId::parse(&p(12).to_string()), Some(p(12)));
    assert_eq!(TabId::parse("t4"), Some(TabId(4)));
    assert_eq!(PaneId::parse("t4"), None);
}

#[test]
fn a_pane_dropped_on_another_takes_the_side_nearest_the_pointer_or_swaps_in_the_middle() {
    use super::super::structure::Side;
    let r = Rect::new(100.0, 50.0, 400.0, 200.0);
    for ((x, y), side) in [
        ((300.0, 150.0), Side::Swap),
        ((210.0, 110.0), Side::Swap),
        ((110.0, 150.0), Side::Left),
        ((490.0, 150.0), Side::Right),
        ((300.0, 55.0), Side::Up),
        ((300.0, 245.0), Side::Down),
        // A corner goes to the nearer edge.
        ((105.0, 90.0), Side::Left),
        ((150.0, 55.0), Side::Up),
    ] {
        assert_eq!(drop_side(r, x, y), side, "at ({x}, {y})");
    }
    assert_eq!(drop_area(r, Side::Left), Rect::new(100.0, 50.0, 200.0, 200.0));
    assert_eq!(drop_area(r, Side::Right), Rect::new(300.0, 50.0, 200.0, 200.0));
    assert_eq!(drop_area(r, Side::Up), Rect::new(100.0, 50.0, 400.0, 100.0));
    assert_eq!(drop_area(r, Side::Down), Rect::new(100.0, 150.0, 400.0, 100.0));
    assert_eq!(drop_area(r, Side::Swap), r);
}
