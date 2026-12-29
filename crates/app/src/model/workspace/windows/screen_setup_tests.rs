use super::tests::app;
use crate::model::commands::Command;
use crate::model::pane::ScreenSetup;
use crate::model::workspace::tests::started_as;

#[test]
fn new_and_moved_tabs_use_their_windows_own_cell_pixels() {
    let mut w = app(Vec::new());
    let first = w.layout.current();
    let setup = |cell_pixels| ScreenSetup {
        answers: Some(yori_vt::Answers { scheme: yori_vt::ColorScheme::Dark, cell_pixels, version: "test".into() }),
        ..Default::default()
    };
    w.set_screen_setup(setup((8, 20)));
    let second = w.new_window().unwrap();
    started_as(&mut w, Some(false));
    w.set_screen_setup(setup((16, 40)));
    w.enter(first);
    w.run(Command::NewTab, &[]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    let tab = w.layout.active().unwrap().id;
    assert_eq!(w.panes[&pane].setup, setup((8, 20)));
    w.move_tab_to(tab, second).unwrap();
    assert_eq!(w.panes[&pane].setup, setup((16, 40)));
}

#[test]
fn a_terminal_only_in_a_block_follows_its_windows_screen_setup() {
    use crate::model::workspace::layouts::tests::show;
    use crate::model::workspace::tests::{connected, local, structured};
    let mut w = connected(None, vec![structured("work", &["tab", "agent"], &[&["tab"]])]);
    show(&mut w, r#"{"format":1,"root":{"type":"terminal"}}"#);
    w.open_terminal(local().as_str(), "work", "agent").unwrap();
    let block = w.keyboard_pane().unwrap();
    assert!(w.layout.window_of_pane(block).is_none());
    let setup = light_setup();
    w.set_screen_setup(setup.clone());
    assert_eq!(w.panes[&block].setup, setup);
}

#[test]
fn a_shared_screen_follows_the_window_where_the_terminal_was_last_used() {
    use crate::model::workspace::layouts::tests::show;
    use crate::model::workspace::tests::{connected, local, structured};
    let mut w = connected(None, vec![structured("work", &["shell"], &[&["shell"]])]);
    let tab = w.keyboard_pane().unwrap();
    let other = w.open_view().unwrap();
    w.enter(other);
    show(&mut w, r#"{"format":1,"root":{"type":"terminal"}}"#);
    w.open_terminal(local().as_str(), "work", "shell").unwrap();
    let block = w.keyboard_pane().unwrap();
    assert_ne!(block, tab);
    assert!(w.panes.are_one(tab, block));
    let setup = light_setup();
    w.panes.use_in(block);
    w.set_screen_setup(setup.clone());
    assert_eq!(w.panes[&tab].setup, setup);
    w.panes.use_in(tab);
    w.relayout();
    assert_eq!(w.panes[&block].setup, ScreenSetup::default());
}

fn light_setup() -> ScreenSetup {
    ScreenSetup {
        answers: Some(yori_vt::Answers {
            scheme: yori_vt::ColorScheme::Light,
            cell_pixels: (16, 40),
            version: "test".into(),
        }),
        ..Default::default()
    }
}

#[test]
fn s253_only_the_sizing_windows_fonts_can_defer_a_shared_terminal() {
    use crate::model::workspace::Effect;
    use crate::model::workspace::layouts::tests::show;
    use crate::model::workspace::tests::{connected, local, structured};
    use yori_client::Event;
    let mut w = connected(None, vec![structured("work", &["shell"], &[&["shell"]])]);
    let first = w.layout.current();
    let tab = w.keyboard_pane().unwrap();
    w.on_pane_event(tab, Event::Redraw(bytes::Bytes::new()));
    w.panes.get_mut(&tab).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    let other = w.open_view().unwrap();
    w.enter(other);
    show(&mut w, r#"{"format":1,"root":{"type":"terminal"}}"#);
    w.open_terminal(local().as_str(), "work", "shell").unwrap();
    let block = w.keyboard_pane().unwrap();
    assert_ne!(tab, block);
    w.layout.touch(other);
    w.win_mut().window_focused = true;
    w.panes.use_in(block);
    w.take_effects();
    w.enter(first);
    w.win_mut().layout.awaiting_fonts = true;
    w.enter(other);
    w.panes.get_mut(&block).unwrap().sent = None;
    w.relayout();
    let (pane, size, source) = w
        .take_effects()
        .into_iter()
        .find_map(|e| match e {
            Effect::Resize { pane, size, source } => Some((pane, size, source)),
            _ => None,
        })
        .unwrap();
    assert_eq!(pane, tab);
    assert!(w.current_resize(tab, size, source));
    w.win_mut().layout.awaiting_fonts = true;
    assert!(!w.current_resize(tab, size, source));
}
