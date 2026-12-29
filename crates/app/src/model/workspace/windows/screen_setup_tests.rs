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
