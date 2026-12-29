use super::super::tests::{connected, geometry, structured};
use super::tests::show;
use crate::model::blocks::NodeId;
use crate::model::commands::Command;

const SIDE: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"panes","id":"left","size":360},{"type":"panes","id":"right"}
]}}"#;

#[test]
fn two_blocks_start_together_then_keep_their_tabs_and_keyboard() {
    let session = structured("pair", &["a", "b", "c"], &[&["a"], &["b"], &["c"]]);
    let mut w = connected(None, vec![session.clone()]);
    let (left, right) = (NodeId::from("left"), NodeId::from("right"));
    show(&mut w, SIDE);
    let g = geometry();
    let pane_area = w.placement().pane_area(&g.insides());
    w.set_geometry(super::super::Geometry { pane_area, ..g });
    let tabs: Vec<_> = w.layout.tabs().iter().map(|t| t.id).collect();
    let (a, b, c) = (tabs[0], tabs[1], tabs[2]);
    w.show_tab(a);
    assert_eq!(w.pane_rects().len(), 2);
    let first = w.keyboard_pane().unwrap();
    w.run(Command::NextPane, &[]).unwrap();
    assert_eq!(w.keyboard_pane(), Some(first));
    w.show_tab(b);
    assert_eq!(w.tab_shown_by(&left), Some(a));
    assert_eq!(w.tab_shown_by(&right), Some(b));
    assert_ne!(w.keyboard_pane(), Some(first));
    w.run(Command::ZoomPane, &[]).unwrap();
    let zoom = w.zoomed_pane();
    w.show_tab(a);
    assert_eq!(w.zoomed_pane(), None);
    assert_eq!(w.keyboard_pane(), Some(first));
    w.run(Command::SelectTab(3), &[]).unwrap();
    assert_eq!(w.tab_shown_by(&left), Some(c));
    w.run(Command::NextPane, &[]).unwrap();
    assert_eq!(w.zoomed_pane(), zoom);
    assert_eq!(w.layout.active().unwrap().id, b);
    let saved = w.saved();
    let mut again = connected(Some(saved), vec![session]);
    show(&mut again, SIDE);
    assert_eq!(again.tab_shown_by(&left), Some(again.layout.tabs()[2].id));
    assert_eq!(again.tab_shown_by(&right), Some(again.layout.tabs()[1].id));
    assert_eq!(again.layout.active().unwrap().id, again.layout.tabs()[1].id);
}

#[test]
fn clicking_the_other_copy_sizes_once_and_a_hidden_copy_cannot_take_keys() {
    use crate::model::workspace::Effect;
    use yori_client::Event;
    let mut w = connected(None, vec![structured("a", &["a"], &[&["a"]])]);
    let pane = w.keyboard_pane().unwrap();
    w.take_effects();
    w.on_pane_event(pane, Event::Redraw(bytes::Bytes::new()));
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    let layout = SIDE.replace(r#""right""#, r#""right","narrow":[{"below":900,"hidden":true}]"#);
    w.win_mut().window.0 = 1200.0;
    show(&mut w, &layout);
    w.set_geometry(geometry());
    let right = w.outside().spot("right").unwrap().content;
    let left = w.outside().spot("left").unwrap().content;
    assert_ne!(right.w, left.w);
    w.take_effects();
    for rect in [right, left, right] {
        w.focus_panes_at((rect.x + 10.0, rect.y + 10.0));
        let effects = w.take_effects();
        assert!(!effects.iter().any(|e| matches!(e, Effect::Attach { .. } | Effect::Detach { .. })));
        let sizes: Vec<_> = effects
            .iter()
            .filter_map(|e| if let Effect::Resize { size, .. } = e { Some(*size) } else { None })
            .collect();
        assert_eq!(sizes, [geometry().cells(rect)]);
        assert_eq!(w.keyboard_pane(), Some(pane));
    }
    w.win_mut().window.0 = 800.0;
    assert_eq!(w.pane_rects().len(), 1);
    assert_eq!(w.keyboard_pane(), None);
    w.focus_panes_at((left.x + 10.0, left.y + 10.0));
    assert_eq!(w.keyboard_pane(), Some(pane));
}

#[test]
fn a_tab_closing_in_the_other_block_leaves_both_on_the_selected_tab() {
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    show(&mut w, SIDE);
    let current = w.layout.active().unwrap().id;
    let other = w.layout.tabs().iter().find(|t| t.id != current).unwrap().id;
    let pane = w.keyboard_pane().unwrap();
    w.show_tab(other);
    assert!(w.shown_in_another_group(current));
    w.layout.remove(pane);
    assert_eq!(w.tab_shown_by(&NodeId::from("right")), Some(other));
    assert_eq!(w.pane_rects().len(), 2);
}
