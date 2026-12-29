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
