use super::*;
use crate::model::commands::Command;
use crate::model::workspace::Effect;
use crate::model::workspace::layouts::tests::show;
use crate::model::workspace::tests::{connected, local, structured};
use bytes::Bytes;
use yori_client::Event;

#[test]
fn s249_the_last_place_with_the_keyboard_sizes_the_one_screen_once() {
    let mut w = connected(None, vec![structured("a", &["a"], &[&["a"]])]);
    let tab = w.keyboard_pane().unwrap();
    w.take_effects();
    w.on_pane_event(tab, Event::Redraw(Bytes::new()));
    w.panes.get_mut(&tab).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes"},{"type":"terminal","size":260,"shows":"chosen","id":"pin"}
    ]}}"#,
    );
    let place = w.place_of_pane(tab).unwrap().clone();
    w.choose(&"pin".into(), (place, TerminalId::new("a"))).unwrap();
    let block = w.keyboard_pane().unwrap();
    assert_ne!(block, tab);
    assert!(w.panes.are_one(tab, block));
    assert_eq!(w.shown_where(tab), [(w.layout.current(), block)]);
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Attach { .. } | Effect::Detach { .. })));
    for pane in [tab, block, tab] {
        w.focus(pane);
        let effects = w.take_effects();
        let sizes: Vec<_> = effects
            .iter()
            .filter_map(|e| if let Effect::Resize { size, .. } = e { Some(*size) } else { None })
            .collect();
        assert_eq!(sizes, [w.seen_pane(pane).unwrap().cells]);
        assert_eq!(w.seen_pane(block).unwrap().is_cropped(), pane == tab);
    }
}

#[test]
fn the_block_keeps_the_last_screen_when_the_tab_ends_the_terminal() {
    let mut w = connected(None, vec![structured("a", &["a"], &[&["a"]])]);
    let tab = w.keyboard_pane().unwrap();
    w.ends_terminals = true;
    w.take_effects();
    w.on_pane_event(tab, Event::Redraw(Bytes::from_static(b"last line")));
    show(&mut w, r#"{"format":1,"root":{"type":"terminal"}}"#);
    w.open_terminal(local().as_str(), "a", "a").unwrap();
    let block = w.keyboard_pane().unwrap();
    assert!(w.run(Command::ClosePane, &[]).is_err());
    w.reset_layout();
    w.focus(tab);
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::EndChecked { .. })));
    w.on_pane_event(tab, Event::Exited(Some(0)));
    let pane = w.panes.get_mut(&block).unwrap();
    assert_eq!(pane.status, crate::model::pane::Status::Exited(Some(0)));
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.frame.rows[0].plain(0, 9), "last line");
}

#[test]
fn the_sixty_fifth_block_waits_until_one_attachment_is_free() {
    use crate::model::pane::Status;
    let names: Vec<_> = (0..=MOST_ATTACHED).map(|i| format!("term{i}")).collect();
    let mut terminals: Vec<_> = names.iter().map(String::as_str).collect();
    terminals.push("tab");
    let mut w = connected(None, vec![structured("work", &terminals, &[&["tab"]])]);
    let blocks: Vec<_> =
        names.iter().map(|id| serde_json::json!({"type":"terminal","shows":"chosen","id":id})).collect();
    show(&mut w, &serde_json::json!({"format":1,"root":{"type":"stack","children":blocks}}).to_string());
    w.take_effects();
    let place = Place::new(local(), yori_client::SessionId::new("work"));
    for name in &names {
        w.choose(&name.as_str().into(), (place.clone(), TerminalId::new(name))).unwrap();
    }
    let last = w.keyboard_pane().unwrap();
    assert!(matches!(&w.panes[&last].status,Status::Waiting(why) if why.in_english().contains("Too many terminals")));
    assert_eq!(w.take_effects().iter().filter(|e| matches!(e, Effect::Attach { .. })).count(), MOST_ATTACHED);
    let first = w.panes_in_blocks(w.win())[0].1;
    w.focus(first);
    w.show_nothing().unwrap();
    assert!(w.panes[&last].attach_sent);
}

#[test]
fn regression_removing_a_block_ends_its_paste_before_held_replies() {
    use crate::model::workspace::tests::inputs;
    let mut w = connected(None, vec![structured("a", &["a"], &[&["a"]])]);
    let tab = w.keyboard_pane().unwrap();
    w.on_pane_event(tab, Event::Redraw(Bytes::new()));
    w.panes.get_mut(&tab).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    show(&mut w, r#"{"format":1,"root":{"type":"terminal"}}"#);
    w.open_terminal(local().as_str(), "a", "a").unwrap();
    let block = w.keyboard_pane().unwrap();
    assert!(w.paste_to(block, format!("\x1b[200~{}\x1b[201~", "x".repeat(300_000)).into_bytes()));
    assert!(w.is_pasting());
    w.take_effects();
    w.panes.get_mut(&tab).unwrap().held_replies = b"\x1b[0n".to_vec();
    w.show_nothing().unwrap();
    w.pump_paste();
    assert_eq!(inputs(&w.take_effects(), tab), [b"\x1b[201~".to_vec(), b"\x1b[0n".to_vec()]);
}

#[test]
fn regression_losing_the_last_tab_reconciles_the_block_limit_and_keeps_the_screen() {
    let names: Vec<_> = (0..=MOST_ATTACHED).map(|i| format!("term{i}")).collect();
    let terminals: Vec<_> = names.iter().map(String::as_str).collect();
    let mut session = structured("work", &terminals, &[&["term0"]]);
    session.role = yori_client::Role::Viewer;
    let mut w = connected(None, vec![session]);
    let tab = w.keyboard_pane().unwrap();
    let blocks: Vec<_> =
        names.iter().map(|id| serde_json::json!({"type":"terminal","shows":"chosen","id":id})).collect();
    show(&mut w, &serde_json::json!({"format":1,"root":{"type":"stack","children":blocks}}).to_string());
    let place = Place::new(local(), yori_client::SessionId::new("work"));
    for name in &names {
        w.choose(&name.as_str().into(), (place.clone(), TerminalId::new(name))).unwrap();
    }
    let attached = |w: &Workspace| w.panes.values().filter(|p| p.attach_sent).count();
    assert_eq!(attached(&w), MOST_ATTACHED + 1);
    for id in w.panes.keys().copied().collect::<Vec<_>>() {
        w.on_pane_event(id, Event::Redraw(Bytes::from_static(b"retained")));
    }
    w.take_effects();
    w.close_pane(tab).unwrap();
    assert_eq!(attached(&w), MOST_ATTACHED);
    assert_eq!(w.take_effects().iter().filter(|e| matches!(e, Effect::Detach { .. })).count(), 1);
    let (waiting, p) = w.panes.shown().find(|(_, p)| !p.attach_sent).unwrap();
    assert!(matches!(p.status, crate::model::pane::Status::Waiting(_)));
    let p = w.panes.get_mut(&waiting).unwrap();
    p.frame.update(&mut p.screen);
    assert_eq!(p.frame.rows[0].plain(0, 8), "retained");
    let other = w.panes.keys().copied().find(|p| *p != waiting).unwrap();
    w.focus(other);
    w.show_nothing().unwrap();
    w.focus(waiting);
    w.relayout();
    assert_eq!(attached(&w), MOST_ATTACHED);
}

#[test]
fn s246_switches_never_reopen_the_watched_terminal() {
    let mut w = connected(None, vec![structured("work", &["agent"], &[&["agent"]])]);
    let mut effects = w.take_effects();
    w.switch_layout("agents").unwrap();
    w.open_terminal(local().as_str(), "work", "agent").unwrap();
    effects.extend(w.take_effects());
    for layout in ["focus", "agents", "focus", "agents", "yori"] {
        w.switch_layout(layout).unwrap();
        w.relayout();
        effects.extend(w.take_effects());
    }
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Attach { .. })).count(), 1);
    assert!(!effects.iter().any(|e| matches!(e, Effect::Detach { .. } | Effect::Leave { .. })));
}

#[test]
fn regression_removing_the_pasting_view_while_taking_control_still_ends_the_paste() {
    use crate::model::workspace::tests::inputs;
    let mut w = connected(None, vec![structured("a", &["a"], &[&["a"]])]);
    let tab = w.keyboard_pane().unwrap();
    w.on_pane_event(tab, Event::Redraw(Bytes::new()));
    show(&mut w, r#"{"format":1,"root":{"type":"terminal"}}"#);
    w.open_terminal(local().as_str(), "a", "a").unwrap();
    let block = w.keyboard_pane().unwrap();
    assert!(w.paste_to(block, format!("\x1b[200~{}\x1b[201~", "x".repeat(300_000)).into_bytes()));
    w.take_effects();
    w.show_nothing().unwrap();
    assert_eq!(inputs(&w.take_effects(), tab), [b"\x1b[201~".to_vec()]);
}

const CHOSEN: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"panes"},{"type":"terminal","size":300,"shows":"chosen","id":"pin","narrow":[{"below":800,"hidden":true}]}
]}}"#;

fn pinned(layout: &str) -> (crate::model::workspace::tests::T, PaneId, PaneId) {
    let mut w = connected(None, vec![structured("a", &["a"], &[&["a"]])]);
    w.win_mut().window = (1200., 800.);
    let tab = w.keyboard_pane().unwrap();
    show(&mut w, layout);
    let place = w.place_of_pane(tab).unwrap().clone();
    w.choose(&"pin".into(), (place, TerminalId::new("a"))).unwrap();
    let block = w.keyboard_pane().unwrap();
    (w, tab, block)
}

fn pad_pin(w: &mut Workspace, padding: f32) {
    let mut theme = crate::model::theme::Theme::dark();
    theme.pane.padding_x = padding;
    let sizes = std::sync::Arc::new(
        [(
            "pin".into(),
            crate::model::blocks::NodeMeasure {
                font: None,
                numbers: Default::default(),
                pane: theme.pane,
                covers: false,
            },
        )]
        .into(),
    );
    w.measure_layout(Default::default(), Some(&sizes));
}

#[test]
fn the_chosen_block_uses_its_own_padding_even_in_a_cached_placement() {
    let (mut w, _, block) = pinned(CHOSEN);
    assert!(w.placement().shown(block).is_some());
    pad_pin(&mut w, 200.);
    assert!(w.placement().shown(block).is_none());
    assert!(w.block_rects().is_empty());
    pad_pin(&mut w, 10.);
    assert!(w.placement().shown(block).is_some());
}

#[test]
fn a_hidden_pin_cannot_supply_the_shared_screen_colours() {
    use crate::model::pane::ScreenSetup;
    let (mut w, tab, block) = pinned(CHOSEN);
    let light = ScreenSetup { colors: crate::model::theme::Theme::light().look.default_colors(), ..Default::default() };
    w.panes.use_in(block);
    w.set_node_screens(ScreenSetup::default(), [("pin".into(), light.clone())].into());
    assert_eq!(w.panes[&tab].setup, light);
    w.win_mut().window.0 = 700.;
    w.relayout();
    assert!(w.panes.are_one(tab, block));
    assert!(w.block_rects().is_empty());
    assert_eq!(w.panes[&tab].setup, ScreenSetup::default());
}

#[test]
fn clearing_the_only_padding_override_resizes_the_pin() {
    let padded = CHOSEN.replace(r#""size":300"#, r#""size":300,"look":{"sizes":{"pane.padding_x":70}}"#);
    let (mut w, _, block) = pinned(&padded);
    let g = w.win().geometry.unwrap();
    w.panes.use_in(block);
    w.relayout();
    let initial = w.panes[&block].cells;
    pad_pin(&mut w, 70.);
    w.set_geometry(g);
    assert_ne!(w.panes[&block].cells, initial);
    super::super::super::layouts::tests::hear(&mut w, &[("test", CHOSEN)]);
    w.measure_layout(Default::default(), None);
    w.set_geometry(g);
    assert_eq!(w.panes[&block].cells, initial);
}
