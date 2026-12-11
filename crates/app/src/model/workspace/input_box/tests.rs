use super::super::tests::{connected, driving, inputs, started};
use crate::model::commands::Command;
use yori_client::Event;

#[test]
fn the_input_box_sends_its_text_and_enter_as_one_input_and_empties() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.run(Command::TerminalInputBox, &[]).unwrap();
    assert_eq!(w.input_box_in(), Some(a));
    w.panes.get_mut(&a).unwrap().input_box.type_text("explain this\nin short");
    w.take_effects();
    assert_eq!(w.send_input_box(b"\r"), Some(a));
    let paste = w.panes[&a].screen.encode_paste("explain this\nin short");
    assert_eq!(inputs(&w.take_effects(), a), vec![[paste, b"\r".to_vec()].concat()], "one input: never Enter alone");
    assert_eq!(w.panes[&a].input_box.text().text(), "");
    assert_eq!(w.input_box_in(), Some(a), "it stays open");
    // Blanks: the Enter alone.
    w.panes.get_mut(&a).unwrap().input_box.type_text("  ");
    assert_eq!(w.send_input_box(b"\r"), Some(a));
    assert_eq!(inputs(&w.take_effects(), a), vec![b"\r".to_vec()]);
    w.run(Command::TerminalInputBox, &[]).unwrap();
    assert_eq!(w.input_box_in(), None);
    assert_eq!(w.send_input_box(b"\r"), None, "closed: nothing to send");
}

#[test]
fn the_input_box_sends_nothing_while_another_drives_and_keeps_its_text() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("kai", false, None));
    w.run(Command::TerminalInputBox, &[]).unwrap();
    w.panes.get_mut(&a).unwrap().input_box.type_text("mine");
    w.take_effects();
    assert_eq!(w.send_input_box(b"\r"), None);
    assert!(inputs(&w.take_effects(), a).is_empty());
    assert_eq!(w.panes[&a].input_box.text().text(), "mine");
    assert!(w.panes[&a].announcement().is_some_and(|n| n.needs_you), "the pane says so");
}

#[test]
fn what_the_input_box_sent_comes_back_when_it_went_nowhere() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.run(Command::TerminalInputBox, &[]).unwrap();
    w.panes.get_mut(&a).unwrap().input_box.type_text("run the tests");
    assert_eq!(w.send_input_box(b"\r"), Some(a));
    w.on_pane_event(a, Event::InputRefused("too much input is waiting".into()));
    assert_eq!(w.panes[&a].input_box.text().text(), "run the tests");
}
