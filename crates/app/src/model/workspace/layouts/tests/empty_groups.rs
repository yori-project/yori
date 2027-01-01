use super::{SIDE, show};
use crate::model::commands::Command;
use crate::model::workspace::tests::{connected, started, structured};

#[test]
fn new_tab_in_an_empty_window_fills_only_the_first_group() {
    let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
    w.on_sessions(vec![]);
    show(&mut w, SIDE);
    assert!(w.layout.tabs().is_empty());
    w.run(Command::NewTab, &[]).unwrap();
    let pane = started(&mut w);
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
    let pane = started(&mut w);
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
    started(&mut w);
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
        let pane = started(&mut w);
        assert_eq!(w.tab_shown_by(&"left".into()), Some(left));
        assert_eq!(w.tab_shown_by(&"right".into()), Some(w.layout.tab_of(pane).unwrap().id));
    }
}
