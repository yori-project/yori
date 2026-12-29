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
