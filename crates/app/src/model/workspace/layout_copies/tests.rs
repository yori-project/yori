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
    let saved = crate::model::layouts::with_changes(&file.text, &file.changes).unwrap();
    let mut file = file;
    file.text = saved.layout.text.clone();
    let others = others.iter().filter(|(name, _)| *name != file.name.as_str());
    let folder: Vec<(&str, &str)> = others.copied().chain([(file.name.as_str(), file.text.as_ref())]).collect();
    w.on_layout_copied(file.id, Ok(CopyResult::Written(saved)));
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
    assert_eq!((file.name.as_str(), &file.over), ("mine", &Over::Inspect));
    assert_eq!(&*file.text, WORK.replace("300", "350"));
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
    assert_eq!(&*written(&mut w, &[("work", WORK)]).text, WORK);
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
    assert!(w.win().prompt.is_none());
    let request = w.layouts.copies.take_asked().pop().unwrap();
    w.on_layout_copied(request.id, Ok(CopyResult::Confirm(WORK.into())));
    assert_eq!(
        w.win().prompt.as_ref().unwrap().text.in_english(),
        "You have a layout work already. Replace its file? What it says now is lost."
    );
    w.answer(false);
    assert!(w.layouts.copies.take_asked().is_empty());
    w.run(Command::SaveLayoutAs, &["WORK".into()]).unwrap();
    assert!(w.win().prompt.is_none());
    let request = w.layouts.copies.take_asked().pop().unwrap();
    w.on_layout_copied(request.id, Ok(CopyResult::Confirm(WORK.into())));
    w.answer(true);
    let before = list_length(&w);
    let file = written(&mut w, &[]);
    assert_eq!((file.name.as_str(), file.over), ("work", Over::Asked(WORK.into())));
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
    let id = w.layouts.copies.take_asked()[0].id;
    w.on_layout_copied(id, Err(says::exists(Theirs::name("mine")).into()));
    assert_eq!(w.win().message.as_ref().unwrap().in_english(), "There is a layout mine already: nothing was written");
    assert_eq!(w.win().layout.showing(), "work");
    assert_ne!(w.win().changed(), []);
    assert_eq!(w.win().message, w.win().layout_notice);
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

#[test]
fn save_does_not_move_a_dragged_flexible_block() {
    for (axis, size, edge) in [("row", r#""rest""#, "left"), ("column", r#"{"content":0.5}"#, "top")] {
        let text = WORK.replace("row", axis).replace("300", size).replace("left", edge);
        let mut w = window();
        super::super::layouts::tests::show(&mut w, &text);
        w.size_node(&"list".into(), 315.);
        let before = w.places().spot("list").unwrap();
        w.copy_layout(Copying::AsShown, "mine").unwrap();
        written(&mut w, &[("test", &text)]);
        assert_eq!(w.places().spot("list").unwrap(), before);
    }
}

#[test]
fn saves_preserve_scroll_and_held_state() {
    for copying in [Copying::AsShown, Copying::AsWritten] {
        let mut w = dragged();
        let node = w.tree().nodes()[1].clone();
        w.win_mut().change(&node, |change| change.held = true);
        w.win_mut().scroll_to("list", 70.);
        w.win_mut().strip_scroll = 25.;
        w.copy_layout(copying, "mine").unwrap();
        written(&mut w, &[("work", WORK)]);
        assert_eq!((w.win().scroll_of("list"), w.win().strip_scroll), (70., 25.));
        assert!(w.win().change_of(&node).held);
    }
}

#[test]
fn late_writes_keep_newer_intent() {
    let mut w = dragged();
    w.copy_layout(Copying::AsShown, "mine").unwrap();
    w.size_node(&"list".into(), 390.);
    let after = list_length(&w);
    written(&mut w, &[("work", WORK)]);
    assert_eq!(list_length(&w), after);
    w.copy_layout(Copying::AsWritten, "another").unwrap();
    w.reset_layout();
    written(&mut w, &[]);
    assert_eq!(w.win().layout.showing(), "yori");
}

#[test]
fn portable_names_exclude_devices() {
    for name in ["CON", "nUl.txt", "COM1", "Lpt².ext", "Aux .txt", "prn"] {
        assert!(new_name(name).is_err(), "{name}");
    }
}

#[test]
fn a_queue_failure_cannot_consume_another_windows_save() {
    let mut w = dragged();
    let first = w.layout.current();
    w.copy_layout(Copying::AsShown, "mine").unwrap();
    let second = w.new_window().unwrap();
    w.copy_layout(Copying::AsShown, "mine").unwrap();
    let [one, two] = w.layouts.copies.take_asked().try_into().unwrap();
    assert_ne!(one.id, two.id);
    w.on_layout_copied(two.id, Err(says::exists(Theirs::name("mine")).into()));
    let saved = crate::model::layouts::with_changes(&one.text, &one.changes).unwrap();
    w.on_layout_copied(one.id, Ok(CopyResult::Written(saved)));
    assert_eq!(w.view_of(first).unwrap().layout.showing(), "mine");
    assert_eq!(w.view_of(second).unwrap().layout.showing(), "work");
    assert!(w.view_of(second).unwrap().layout_notice.is_some());
}

#[test]
fn unlisted_is_written_but_not_activated() {
    let mut w = dragged();
    let costs = crate::model::counted::costs_of(|| w.copy_layout(Copying::AsShown, "mine").unwrap());
    assert_eq!(costs.parsed, 0);
    let id = w.layouts.copies.take_asked()[0].id;
    w.on_layout_copied(id, Ok(CopyResult::Unlisted));
    assert_eq!(w.win().layout.showing(), "work");
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("saved"));
    assert!(!w.win().changed().is_empty());
}

#[test]
fn an_overwrite_keeps_a_drag_made_while_the_write_was_pending() {
    let mut w = dragged();
    w.copy_layout(Copying::AsShown, "work").unwrap();
    let initial = w.layouts.copies.take_asked().pop().unwrap();
    w.on_layout_copied(initial.id, Ok(CopyResult::Confirm(WORK.into())));
    w.answer(true);
    w.size_node(&"list".into(), 375.5);
    let before = list_length(&w);
    let file = written(&mut w, &[]);
    assert!(file.text.contains("350"));
    assert_eq!(list_length(&w), before);
    assert_eq!(w.win().changed().len(), 1);
}

#[test]
fn switching_away_and_back_still_supersedes_a_save() {
    let mut w = dragged();
    w.copy_layout(Copying::AsShown, "mine").unwrap();
    w.switch_layout("yori").unwrap();
    w.switch_layout("work").unwrap();
    written(&mut w, &[("work", WORK)]);
    assert_eq!(w.win().layout.showing(), "work");
    assert_eq!(w.win().changed().len(), 1);
}

#[test]
fn a_covered_account_cannot_report_a_failed_save() {
    let mut w = window();
    super::super::layouts::tests::show(
        &mut w,
        r#"{"format":1,"root":{"type":"account",
        "floats":[{"type":"agents","width":{"share":1},"height":{"share":1}}]}}"#,
    );
    w.win_mut().layout_notice = None;
    w.copy_layout(Copying::AsShown, "mine").unwrap();
    let id = w.layouts.copies.take_asked()[0].id;
    w.on_layout_copied(id, Err(says::verification_failed().into()));
    assert_eq!(w.win().layout_notice, Some(says::verification_failed().into()));
}

#[test]
fn saving_and_duplicating_preserve_the_exact_root_look() {
    let look = r##""look": { "theme":"system", "background": [ {"image":"images/sky.png"}, "none" ],
        "each-pane": { "background":{"color":"#102030","opacity":0.500}, "program-background":0.6 } }"##;
    let text = WORK.replace(r#""type": "row""#, &format!(r#""type": "row", {look}"#));
    for (command, expected) in
        [(Command::SaveLayoutAs, text.replace("300", "350")), (Command::DuplicateLayout, text.clone())]
    {
        let mut w = window();
        super::super::layouts::tests::show(&mut w, &text);
        w.size_node(&"list".into(), 350.0);
        w.run(command, &["new".into()]).unwrap();
        assert_eq!(&*written(&mut w, &[]).text, expected);
        let saved = crate::model::layouts::read(&expected).unwrap();
        assert!(saved.has_look);
        for name in ["focus", "agents", "yori"] {
            w.switch_layout(name).unwrap();
            assert!(w.win().layout.shown().is_none_or(|l| !l.has_look));
        }
        w.switch_layout("new").unwrap();
        hear(&mut w, &[("new", &expected)]);
        assert_eq!(w.win().layout.shown().unwrap(), &saved);
        w.reset_layout();
        assert_eq!(w.win().layout.showing(), "yori");
        assert!(w.win().layout.shown().is_none());
    }
}

mod editor {
    use super::*;
    use crate::model::layouts::editor::{Edit, Property, prepare};

    fn send(w: &mut Workspace, edit: Edit) -> NewFile {
        w.edit_layout(edit);
        assert!(w.editing_layout());
        w.layouts.copies.take_asked().pop().unwrap()
    }

    #[test]
    fn a_watcher_echo_before_or_after_the_reply_records_exactly_one_snapshot() {
        for early in [true, false] {
            let mut w = dragged();
            let before = list_length(&w);
            let request = send(&mut w, Edit::Change { id: "list".into(), field: Property::Hidden(true), below: None });
            let saved = prepare(&request).unwrap();
            let text = saved.layout.text.clone();
            if early {
                hear(&mut w, &[("work", &text)]);
            }
            w.on_layout_copied(request.id, Ok(CopyResult::Written(saved)));
            hear(&mut w, &[("work", &text)]);
            assert_eq!(w.previous_layout().unwrap().as_ref(), WORK);
            assert!(w.places().spot("list").is_none());
            let undo = Edit::Undo(w.previous_layout().unwrap().clone());
            let request = send(&mut w, undo);
            assert_eq!(request.over, Over::Asked(text));
            w.on_layout_copied(request.id, Ok(CopyResult::Written(prepare(&request).unwrap())));
            assert_eq!(w.win().layout.shown().unwrap().text.as_ref(), WORK);
            assert!(w.previous_layout().is_none());
            assert_eq!(list_length(&w), before);
        }
    }

    #[test]
    fn save_keeps_a_newer_drag_and_failure_keeps_undo() {
        let mut w = dragged();
        let request = send(&mut w, Edit::Save);
        w.size_node(&"list".into(), 390.);
        let after = list_length(&w);
        w.on_layout_copied(request.id, Ok(CopyResult::Written(prepare(&request).unwrap())));
        assert_eq!(list_length(&w), after);
        assert!(w.win().layout.shown().unwrap().text.contains("350"));
        let failed = send(&mut w, Edit::Save);
        w.on_layout_copied(failed.id, Err(says::verification_failed().into()));
        assert_eq!(w.previous_layout().unwrap().as_ref(), WORK);
        assert_eq!(list_length(&w), after);
    }

    #[test]
    fn the_inspector_follows_narrow_rules_and_clears_only_the_edited_override() {
        let mut w = window();
        let text = WORK.replace("300", r#"300, "narrow": [{"below":950,"size":250,"hidden":false}]"#);
        super::super::super::layouts::tests::show(&mut w, &text);
        w.win_mut().window.0 = 900.;
        let node = w.tree().nodes()[1].clone();
        w.win_mut().change(&node, |change| {
            change.hidden = Some(true);
            change.len = Some(260.);
        });
        assert!(w.inspected_hidden(&node));
        let edit = w.change_layout_field(&node, Property::Hidden(false));
        let request = send(&mut w, edit);
        w.on_layout_copied(request.id, Ok(CopyResult::Written(prepare(&request).unwrap())));
        assert!(!w.inspected_hidden(&node));
        assert_eq!(w.win().change_of(&node).len, Some(260.));
        let edit = w.change_layout_field(&node, Property::Fixed(270.));
        let request = send(&mut w, edit);
        w.on_layout_copied(request.id, Ok(CopyResult::Written(prepare(&request).unwrap())));
        assert_eq!(&*w.win().layout.shown().unwrap().text, text.replace("250", "270"));
        assert!(w.win().changed().is_empty());
        assert_eq!(w.inspected_size(&node), crate::model::blocks::Length::Fixed(270.));
    }

    #[test]
    fn shipped_layouts_and_late_replies_never_replace_the_current_choice() {
        let mut w = dragged();
        let request = send(&mut w, Edit::Save);
        for name in ["yori", "focus", "scene", "agents"] {
            w.switch_layout(name).unwrap();
            w.edit_layout(Edit::Remove("window".into()));
            assert!(w.layouts.copies.take_asked().is_empty());
        }
        w.on_layout_copied(request.id, Ok(CopyResult::Written(prepare(&request).unwrap())));
        assert_eq!(w.win().layout.showing(), "agents");
        w.edit_layout(Edit::Save);
        assert!(w.layouts.copies.take_asked().is_empty());
        assert!(w.previous_layout().is_none());
    }

    fn commit(w: &mut Workspace, edit: Edit) {
        let request = send(w, edit);
        w.on_layout_copied(request.id, Ok(CopyResult::Written(prepare(&request).unwrap())));
    }

    #[test]
    fn a_different_window_never_resets_the_open_editor() {
        let mut w = dragged();
        w.open_settings();
        w.settings_section = crate::model::workspace::Section::Layouts;
        w.layouts.copies.editor.live = true;
        let owner = w.layout.current();
        let edit = w.change_layout_field(&w.tree().nodes()[1], Property::Hidden(true));
        commit(&mut w, edit);
        w.layouts.copies.editor.selected = Some("list".into());
        let other = w.new_window().unwrap();
        for action in ["switch", "reset", "duplicate"] {
            w.enter(other);
            assert!(!w.layout_overlay());
            match action {
                "switch" => w.switch_layout("focus").unwrap(),
                "reset" => w.reset_layout(),
                _ => {
                    w.copy_layout(Copying::AsWritten, "another").unwrap();
                    let file = w.layouts.copies.take_asked().pop().unwrap();
                    w.on_layout_copied(file.id, Ok(CopyResult::Written(prepare(&file).unwrap())));
                }
            }
            w.enter(owner);
            assert!(w.layout_overlay());
            assert_eq!(w.layouts.copies.editor.selected, Some("list".into()), "{action}");
            assert_eq!(&**w.previous_layout().unwrap(), WORK);
        }
        w.reset_layout();
        assert!(w.layouts.copies.editor.selected.is_none());
    }

    #[test]
    fn dragged_rest_uses_the_actual_pixel_length() {
        let mut w = window();
        super::super::super::layouts::tests::show(&mut w, &WORK.replace("300", r#""rest""#));
        w.size_node(&"list".into(), 355.75);
        assert_eq!(w.inspected_size(&w.tree().nodes()[1]), crate::model::blocks::Length::Fixed(356.));
    }

    #[test]
    fn repeated_nudges_leave_the_previous_structural_edit_reachable() {
        let mut w = dragged();
        commit(&mut w, Edit::Add("list".into(), crate::model::blocks::Block::Files, crate::model::blocks::Side::Right));
        let before = w.win().layout.shown().unwrap().text.clone();
        for i in 1..=20 {
            let edit = w.change_layout_field(&w.tree().nodes()[1], Property::Fixed(350. + i as f32 * 10.));
            commit(&mut w, edit);
        }
        assert_eq!(w.previous_layout(), Some(&before));
        commit(&mut w, Edit::Undo(before));
        assert_eq!(&**w.previous_layout().unwrap(), WORK);
    }

    #[test]
    fn selected_values_do_not_write_unless_clearing_a_matching_override() {
        use crate::model::layouts::editor::Agents;
        let mut w = dragged();
        let node = w.tree().nodes()[1].clone();
        let revision = w.editor_revision();
        for field in [Property::Lists(Agents::Window), Property::Edge(node.draws.edge), Property::Hidden(false)] {
            let edit = w.change_layout_field(&node, field);
            w.edit_layout(edit);
            assert!(w.layouts.copies.take_asked().is_empty());
            assert_eq!(w.editor_revision(), revision);
        }
        let edit = w.change_layout_field(&node, Property::Fixed(300.));
        commit(&mut w, edit);
        assert_eq!(w.win().change_of(&node).len, None);
        let edit = w.change_layout_field(&node, Property::Fixed(300.));
        w.edit_layout(edit);
        assert!(w.layouts.copies.take_asked().is_empty());
    }

    #[test]
    fn watcher_echo_with_equivalent_spelling_keeps_the_loaded_revision() {
        for spelling in ["work", "WORK"] {
            let mut w = dragged();
            let request = send(&mut w, Edit::Save);
            let saved = prepare(&request).unwrap();
            hear(&mut w, &[("work", &saved.layout.text)]);
            w.win_mut().layout.name = spelling.into();
            let revision = w.editor_revision();
            w.size_node(&"list".into(), 395.);
            let dragged = list_length(&w);
            w.on_layout_copied(request.id, Ok(CopyResult::Written(saved)));
            assert_eq!(w.editor_revision(), revision);
            assert_eq!(&**w.previous_layout().unwrap(), WORK);
            assert_eq!(list_length(&w), dragged);
        }
    }
}
