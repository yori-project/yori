use super::super::tests::{connected, geometry, structured};
use super::tests::show;
use crate::model::blocks::NodeId;
use crate::model::commands::Command;

const SIDE: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"panes","id":"left","size":360},{"type":"panes","id":"right"}
]}}"#;

fn show_here(w: &mut super::super::Workspace, tab: crate::model::layout::TabId) {
    w.layout.select(w.layout.current(), tab);
    w.relayout();
}

#[test]
fn two_blocks_keep_their_tabs_and_keyboard_after_an_explicit_copy() {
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
    w.focus_group(&right);
    show_here(&mut w, a);
    w.focus_group(&left);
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
    let tab = w.layout.active().unwrap().id;
    w.focus_group(&"right".into());
    show_here(&mut w, tab);
    w.focus_group(&"left".into());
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
fn a_tab_closing_in_the_other_block_leaves_it_empty() {
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    show(&mut w, SIDE);
    let current = w.layout.active().unwrap().id;
    let other = w.layout.tabs().iter().find(|t| t.id != current).unwrap().id;
    let pane = w.keyboard_pane().unwrap();
    w.focus_group(&"right".into());
    w.show_tab(other);
    assert!(w.shown_in_another_group(current));
    w.layout.remove(pane);
    assert_eq!(w.tab_shown_by(&NodeId::from("right")), Some(other));
    assert_eq!(w.tab_shown_by(&"left".into()), None);
    assert_eq!(w.pane_rects().len(), 1);
}

const STACKED: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"panes","id":"left"},{"type":"stack","id":"stack","children":[
    {"type":"panes","id":"right"},{"type":"agents","id":"list"}]}
]}}"#;

#[test]
fn regression_selecting_a_tab_in_a_concealed_group_uses_a_visible_copy() {
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    show(&mut w, STACKED);
    let (a, b) = (w.layout.tabs()[0].id, w.layout.tabs()[1].id);
    w.show_tab(a);
    w.focus_group(&"right".into());
    w.show_tab(b);
    w.turn_stack("stack".into(), "list".into());
    w.focus_group(&"left".into());
    w.show_tab(b);
    assert_eq!(w.keyboard_pane(), Some(w.layout.tab(b).unwrap().stored_focus()));
    assert_eq!(w.tab_shown_by(&"left".into()), Some(b));
}

#[test]
fn regression_the_initial_group_is_visible() {
    let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"stack","first":"right","children":[{"type":"panes","id":"left"},{"type":"panes","id":"right"}]}}"#,
    );
    assert!(w.keyboard_pane().is_some());
}

#[test]
fn regression_zoom_belongs_to_one_copy_of_a_split() {
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a", "b"]])]);
    show(&mut w, SIDE);
    let [a, b] = w.layout.all_panes()[..] else { panic!() };
    w.toggle_zoom(Some(a)).unwrap();
    w.focus_group(&"right".into());
    let tab = w.layout.tab_of(b).unwrap().id;
    show_here(&mut w, tab);
    w.focus(b);
    assert_eq!(w.keyboard_pane(), Some(b));
    assert_eq!(w.pane_rects().len(), 3);
    w.focus_group(&"left".into());
    assert_eq!(w.keyboard_pane(), Some(a));
    assert_eq!(w.zoomed_pane(), Some(a));
}

#[test]
fn regression_sizing_prefers_the_last_used_of_several_visible_copies() {
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    w.win_mut().window.0 = 1400.;
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[{"type":"panes","id":"left","size":240},{"type":"panes","id":"middle","size":420},{"type":"panes","id":"right"}]}}"#,
    );
    let (a, b) = (w.layout.tabs()[0].id, w.layout.tabs()[1].id);
    w.show_tab(a);
    w.focus_group(&"right".into());
    w.show_tab(b);
    w.focus_group(&"middle".into());
    show_here(&mut w, a);
    let pane = w.keyboard_pane().unwrap();
    let cells = w.panes[&pane].cells;
    w.show_tab(b);
    assert_eq!(w.panes[&pane].cells, cells);
}

#[test]
fn regression_hiding_the_only_copy_does_not_size_it_from_an_unrelated_group() {
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    show(&mut w, &STACKED.replace(r#""id":"left""#, r#""id":"left","size":250"#));
    let (a, b) = (w.layout.tabs()[0].id, w.layout.tabs()[1].id);
    w.show_tab(a);
    w.focus_group(&"right".into());
    w.show_tab(b);
    let pane = w.keyboard_pane().unwrap();
    let cells = w.panes[&pane].cells;
    w.turn_stack("stack".into(), "list".into());
    w.focus_group(&"left".into());
    assert_eq!(w.panes[&pane].cells, cells);
}

#[test]
fn regression_returning_restores_both_selections_including_the_active_one() {
    let mut w = connected(None, vec![structured("pair", &["a", "b", "c"], &[&["a"], &["b"], &["c"]])]);
    show(&mut w, SIDE);
    let (a, b, c) = (w.layout.tabs()[0].id, w.layout.tabs()[1].id, w.layout.tabs()[2].id);
    w.show_tab(a);
    w.focus_group(&"right".into());
    w.show_tab(b);
    w.switch_layout("focus").unwrap();
    w.show_tab(c);
    show(&mut w, SIDE);
    assert_eq!(w.tab_shown_by(&"left".into()), Some(a));
    assert_eq!(w.tab_shown_by(&"right".into()), Some(b));
    assert_eq!(w.layout.active().unwrap().id, b);
}

#[test]
fn regression_explicit_choice_cancels_a_deferred_selection() {
    let mut w = connected(None, vec![structured("pair", &["a", "b", "c"], &[&["a"], &["b"], &["c"]])]);
    show(&mut w, SIDE);
    let (a, b, c) = (w.layout.tabs()[0].id, w.layout.tabs()[1].id, w.layout.tabs()[2].id);
    w.show_tab(a);
    let window = w.layout.current();
    let mut saved = w.saved_tab_ref(c).unwrap();
    saved.session = "later".into();
    w.switch_layout("focus").unwrap();
    w.win_mut().layout.panes[0].shown.insert("right".into(), saved);
    show(&mut w, SIDE);
    w.focus_group(&"right".into());
    w.show_tab(b);
    w.focus_group(&"left".into());
    assert_eq!(
        w.saved_windows().iter().find(|s| s.id == window.to_string()).unwrap().block_tabs[0].shown["right"],
        w.saved_tab_ref(b).unwrap()
    );
}

#[test]
fn regression_moving_a_tab_clears_destination_block_focus() {
    use super::super::tests::local;
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    let dest = w.layout.current();
    let tab = w.layout.tabs()[1].id;
    let other = w.new_window().unwrap();
    w.move_tab_to(tab, other).unwrap();
    w.enter(dest);
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"},{"type":"terminal","id":"pin","shows":"chosen"}]}}"#,
    );
    let place = w.place_of_tab(w.layout.tabs()[0].id).unwrap().clone();
    assert_eq!(place.machine, local());
    w.choose(&"pin".into(), (place, yori_client::TerminalId::new("a"))).unwrap();
    assert!(w.chose_a_block());
    w.move_tab_to(tab, dest).unwrap();
    assert_eq!(w.placement_of(dest).unwrap().keyboard(), Some(w.layout.tab(tab).unwrap().stored_focus()));
}

const TURN: &str = r#"{"format":1,"root":{"type":"stack","id":"work","first":"a","children":[{"type":"agents","id":"a"},{"type":"panes","id":"b"},{"type":"account","id":"c"}]}}"#;

#[test]
fn regression_stack_turn_survives_saving_while_another_layout_is_shown() {
    let session = structured("pair", &["a"], &[&["a"]]);
    let mut w = connected(None, vec![session.clone()]);
    show(&mut w, TURN);
    w.turn_stack("work".into(), "b".into());
    w.switch_layout("focus").unwrap();
    let saved = serde_json::from_value(serde_json::to_value(w.saved()).unwrap()).unwrap();
    let mut w = connected(Some(saved), vec![session]);
    show(&mut w, TURN);
    assert!(w.outside().spot("b").is_some());
}

#[test]
fn regression_editing_first_discards_a_stack_turn() {
    let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
    show(&mut w, TURN);
    w.turn_stack("work".into(), "b".into());
    super::tests::hear(&mut w, &[("test", &TURN.replace(r#""first":"a""#, r#""first":"c""#))]);
    assert!(w.outside().spot("c").is_some());
}

#[test]
fn regression_a_tab_command_supersedes_the_pending_window_selection() {
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    show(&mut w, SIDE);
    let (a, b) = (w.layout.tabs()[0].id, w.layout.tabs()[1].id);
    let (place, tab) = w.strip.tab_keys[&a].clone();
    let window = w.layout.current();
    w.strip.window_selected.push((window, place, tab));
    w.run(Command::SelectTab(2), &[]).unwrap();
    w.rebuild();
    assert_eq!(w.layout.active().unwrap().id, b);
}

#[test]
fn removing_a_stack_child_discards_the_saved_turn_even_if_it_returns() {
    let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
    show(&mut w, TURN);
    w.turn_stack("work".into(), "b".into());
    super::tests::hear(&mut w, &[("test", &TURN.replace(r#""id":"b""#, r#""id":"replacement""#))]);
    super::tests::hear(&mut w, &[("test", TURN)]);
    assert!(w.outside().spot("a").is_some());
}

#[test]
fn regression_first_visible_group_is_chosen_before_the_first_listing() {
    let mut w = super::super::tests::not_listed(None);
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"stack","first":"right","children":[{"type":"panes","id":"left"},{"type":"panes","id":"right"}]}}"#,
    );
    w.on_sessions(vec![structured("work", &["a"], &[&["a"]])]);
    assert!(w.keyboard_pane().is_some());
}

#[test]
fn new_tab_in_an_empty_window_fills_only_the_first_group() {
    let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
    w.on_sessions(vec![]);
    show(&mut w, SIDE);
    assert!(w.layout.tabs().is_empty());
    w.run(Command::NewTab, &[]).unwrap();
    let pane = super::super::tests::started(&mut w);
    assert_eq!(w.keyboard_pane(), Some(pane));
    assert_eq!(w.tab_shown_by(&"right".into()), None);
    assert_eq!(w.pane_rects().len(), 1);
}

#[test]
fn switching_with_one_tab_leaves_the_second_group_empty() {
    let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
    let before = w.layout.active().unwrap().id;
    show(&mut w, SIDE);
    assert_eq!(w.tab_shown_by(&"left".into()), Some(before));
    assert_eq!(w.tab_shown_by(&"right".into()), None);
}

#[test]
fn clicking_an_empty_group_targets_new_tab_without_stealing_its_neighbour() {
    let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
    show(&mut w, SIDE);
    let before = w.layout.active().unwrap().id;
    let right = w.outside().spot("right").unwrap().content;
    w.focus_panes_at((right.x + 10., right.y + 10.));
    assert_eq!(w.keyboard_pane(), None);
    assert_eq!(w.type_bytes(b"stay here".to_vec()), None);
    w.run(Command::NewTab, &[]).unwrap();
    let pane = super::super::tests::started(&mut w);
    assert_eq!(w.keyboard_pane(), Some(pane));
    assert_eq!(w.tab_shown_by(&"left".into()), Some(before));
    assert_eq!(w.tab_shown_by(&"right".into()), Some(w.layout.tab_of(pane).unwrap().id));
}

#[test]
fn closing_a_groups_tab_keeps_it_empty_through_rebuild_and_restore() {
    let first = structured("pair", &["a"], &[&["a"]]);
    let mut w = connected(None, vec![first.clone()]);
    show(&mut w, SIDE);
    let before = w.layout.active().unwrap().id;
    w.focus_group(&"right".into());
    w.run(Command::NewTab, &[]).unwrap();
    super::super::tests::started(&mut w);
    w.ends_terminals = true;
    w.run(Command::ClosePane, &[]).unwrap();
    w.take_effects();
    w.rebuild();
    assert_eq!(w.tab_shown_by(&"left".into()), Some(before));
    assert_eq!(w.tab_shown_by(&"right".into()), None);
    assert_eq!(w.keyboard_pane(), None);
    let mut restored = connected(Some(w.saved()), vec![first]);
    show(&mut restored, SIDE);
    assert!(restored.tab_shown_by(&"left".into()).is_some());
    assert_eq!(restored.tab_shown_by(&"right".into()), None);
    assert_eq!(restored.keyboard_pane(), None);
}

#[test]
fn inline_menu_offers_open_tabs_first_and_only_an_explicit_pick_copies_one() {
    use crate::model::workspace::quick_actions::NewTabSection;
    let mut w = connected(None, vec![structured("pair", &["a", "b"], &[&["a"], &["b"]])]);
    show(&mut w, SIDE);
    let first = w.layout.tabs()[0].id;
    w.show_tab(first);
    let button = w.outside().spot("right").unwrap().content;
    w.open_block_menu("right".into(), button).unwrap();
    assert!(w.focused_group(&"right".into()));
    let rows = w.menu_rows(w.win().new_tab_menu.as_ref().unwrap());
    assert!(matches!(rows[0].section, Some(NewTabSection::OpenTabs)));
    assert_eq!(rows[0].says, "Shown");
    assert!(rows[1].says.is_empty());
    assert!(rows[2].section.is_some());
    w.new_tab_menu_pick(None).unwrap();
    assert_eq!(w.tab_shown_by(&"left".into()), Some(first));
    assert_eq!(w.tab_shown_by(&"right".into()), Some(first));
    assert_eq!(w.pane_rects().len(), 2);
}

#[test]
fn both_new_tab_menus_launch_into_the_focused_empty_group() {
    use crate::model::workspace::quick_actions::NewTabRowKind;
    for inline in [true, false] {
        let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
        show(&mut w, SIDE);
        let left = w.layout.active().unwrap().id;
        if inline {
            let button = w.outside().spot("right").unwrap().content;
            w.open_block_menu("right".into(), button).unwrap();
        } else {
            w.focus_group(&"right".into());
            w.run(Command::NewTabMenu, &[]).unwrap();
        }
        let menu = w.win().new_tab_menu.as_ref().unwrap();
        let rows = w.menu_rows(menu);
        assert_eq!(menu.anchor().is_some(), inline);
        assert_eq!(matches!(rows[0].kind, NewTabRowKind::Existing(_)), inline);
        let terminal = rows.iter().position(|r| matches!(r.kind, NewTabRowKind::Terminal)).unwrap();
        w.new_tab_menu_pick(Some(terminal)).unwrap();
        let pane = super::super::tests::started(&mut w);
        assert_eq!(w.tab_shown_by(&"left".into()), Some(left));
        assert_eq!(w.tab_shown_by(&"right".into()), Some(w.layout.tab_of(pane).unwrap().id));
    }
}
