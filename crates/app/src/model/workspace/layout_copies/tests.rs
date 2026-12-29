use super::super::layouts::tests::{hear, shown};
use super::super::tests::{T, connected, terminal};
use super::*;
use crate::model::commands::Command;
use crate::model::jump::Target;
use yori_client::TerminalState;

const WORK: &str = r#"{ "format": 1, "note": "mine", "root": { "type": "row", "children": [
    { "type": "panes" }, { "type": "agents", "id": "list", "size": 300, "drag-edge": "left" }
] } }"#;

fn window() -> T {
    connected(None, vec![terminal("a", TerminalState::Running)])
}

/// A window that shows the layout `work`, whose list was dragged to 350.
fn dragged() -> T {
    let mut w = window();
    hear(&mut w, &[("work", WORK)]);
    w.run(Command::SwitchLayout, &["work".into()]).unwrap();
    hear(&mut w, &[("work", WORK)]);
    w.size_node(&"list".into(), 350.0);
    w
}

fn list_length(w: &Workspace) -> f32 {
    w.places().spot("list").unwrap().slot.w
}

/// The one file to write is written, and the folder has it besides `others`.
fn written(w: &mut Workspace, others: &[(&str, &str)]) -> NewFile {
    let [file] = w.layouts.copies.take_asked().try_into().expect("one file");
    let text = file.text.clone();
    let others = others.iter().filter(|(name, _)| *name != file.name);
    let folder: Vec<(&str, &str)> = others.copied().chain([(file.name.as_str(), text.as_str())]).collect();
    hear(w, &folder);
    w.on_layout_copied(&file.name, Ok(()));
    hear(w, &folder);
    file
}

#[test]
fn saved_as_a_layout_it_has_the_drags_in_its_file_and_the_window_shows_it() {
    let mut w = dragged();
    let before = list_length(&w);
    w.run(Command::SaveLayoutAs, &[" mine ".into()]).unwrap();
    assert_eq!(w.win().layout.showing(), "work", "until it is written");
    let file = written(&mut w, &[("work", WORK)]);
    assert_eq!((file.name.as_str(), &file.over), ("mine", &Over::Nothing));
    assert_eq!(file.text, WORK.replace("300", "350"));
    assert_eq!((w.win().layout.showing(), list_length(&w)), ("mine", before));
    assert_eq!(w.win().changed(), [], "the file says it all");
    w.run(Command::SwitchLayout, &["work".into()]).unwrap();
    hear(&mut w, &[("work", WORK)]);
    assert_eq!(list_length(&w), before, "the first one's drags stay with it");
}

#[test]
fn a_duplicate_is_the_file_as_it_is_and_the_window_keeps_its_drags() {
    let mut w = dragged();
    let before = list_length(&w);
    w.run(Command::DuplicateLayout, &["copy".into()]).unwrap();
    assert_eq!(written(&mut w, &[("work", WORK)]).text, WORK);
    assert_eq!((w.win().layout.showing(), list_length(&w)), ("copy", before));
}

#[test]
fn yoris_own_layout_is_copied_with_its_sidebar_as_it_is() {
    for command in [Command::SaveLayoutAs, Command::DuplicateLayout] {
        let mut w = window();
        w.size_node(&"sidebar".into(), 320.0);
        let (blocks, places) = (shown(&w), w.places());
        w.run(command, &["mine".into()]).unwrap();
        written(&mut w, &[]);
        assert_eq!(w.win().layout.showing(), "mine");
        assert_eq!(shown(&w), blocks);
        for place in &places.drawn {
            assert_eq!(w.places().get(&place.id).map(|p| p.spot), Some(place.spot), "{:?} by {command:?}", place.id);
        }
    }
    let mut w = window();
    w.close_sidebar();
    w.run(Command::SaveLayoutAs, &["mine".into()]).unwrap();
    written(&mut w, &[]);
    assert!(w.places().get("sidebar").unwrap().folded);
}

#[test]
fn a_layout_there_goes_only_once_the_person_agrees() {
    let mut w = dragged();
    w.run(Command::SaveLayoutAs, &["WORK".into()]).unwrap();
    assert_eq!(
        w.win().prompt.as_ref().unwrap().text.in_english(),
        "You have a layout work already. Replace its file? What it says now is lost."
    );
    w.answer(false);
    assert!(w.layouts.copies.take_asked().is_empty());
    w.run(Command::SaveLayoutAs, &["WORK".into()]).unwrap();
    w.answer(true);
    let before = list_length(&w);
    let file = written(&mut w, &[]);
    assert_eq!((file.name.as_str(), file.over), ("work", Over::Asked(Some(WORK.into()))));
    assert_eq!(list_length(&w), before);
    assert_eq!(w.win().changed(), [], "its own file says them now");
}

#[test]
fn a_name_that_cant_be_one_is_refused_and_nothing_is_written() {
    let mut w = window();
    for (name, why) in [
        ("Yori", "Yori is the name of one of Yori's own layouts: give yours another"),
        ("focus", "focus is the name of one of Yori's own layouts: give yours another"),
        ("", "A layout's name is 1 to 64 characters, with none of / \\ < > : \" | ? * and no dot at its start or end"),
    ] {
        assert_eq!(w.copy_layout(Copying::AsShown, name).unwrap_err().in_english(), why, "{name}");
    }
    for name in ["../up", ".git", "a:b", "end.", "turn\u{202e}ed", &"a".repeat(65)] {
        assert!(w.copy_layout(Copying::AsShown, name).is_err(), "{name}");
    }
    assert!(w.layouts.copies.take_asked().is_empty() && w.win().prompt.is_none());
}

#[test]
fn one_that_cant_be_written_is_said_and_the_window_stays_as_it_is() {
    let mut w = dragged();
    w.run(Command::SaveLayoutAs, &["mine".into()]).unwrap();
    w.on_layout_copied("mine", Err(says::exists(Theirs::name("mine")).into()));
    assert_eq!(w.win().message.as_ref().unwrap().in_english(), "There is a layout mine already: nothing was written");
    assert_eq!(w.win().layout.showing(), "work");
    assert_ne!(w.win().changed(), []);
}

#[test]
fn a_name_is_asked_for_where_jump_anywhere_is_and_only_the_copying_is_listed() {
    let mut w = window();
    for command in [Command::SaveLayoutAs, Command::DuplicateLayout] {
        assert!(w.jump_items().iter().any(|item| item.target == Target::Command(command)));
        w.run(command, &[]).unwrap();
        w.refresh_jump();
        let mut jump = w.win_mut().jump.take().unwrap();
        jump.type_text("no such thing", &[]);
        assert_eq!(jump.results.len(), 1);
        assert!(
            matches!(jump.selected_item().unwrap().target, Target::NameLayout(copying) if copying.command() == command)
        );
    }
}
