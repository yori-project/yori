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
    for (name, _) in crate::model::layouts::built_ins() {
        w.switch_layout(name).unwrap();
        w.edit_layout(Edit::Remove("window".into()));
        assert!(w.layouts.copies.take_asked().is_empty());
    }
    w.switch_layout("agents").unwrap();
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

fn live_settings() -> T {
    let mut w = window();
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(crate::model::workspace::Section::Layouts);
    let editor = &mut w.layouts.copies.editor;
    editor.live = true;
    editor.selected = Some("sidebar".into());
    editor.open_menu(Menu::Tree, Default::default());
    w
}

#[test]
fn leaving_layouts_releases_input_and_closes_the_menu() {
    use crate::model::workspace::Section;
    let mut w = live_settings();
    w.show_section(Section::General);
    w.show_section(Section::Layouts);
    assert!(!w.layout_overlay());
    assert!(w.layouts.copies.editor.menu.is_none());
}

#[test]
fn moving_settings_leaves_the_editor_with_its_original_window() {
    let mut w = live_settings();
    w.tab_to_new_window(None).unwrap();
    let editor = &w.layouts.copies.editor;
    assert!(!editor.live && editor.menu.is_none() && editor.selected.is_none());
}

#[test]
fn paired_resize_writes_both_breakpoints_and_retires_only_matching_sizes() {
    let mut w = window();
    let original = r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes","id":"left","size":400,"narrow":[{"below":1400,"size":320}]},
        {"type":"agents","id":"right","size":300,"narrow":[{"below":1300,"size":250}]}
    ]}}"#;
    super::super::super::layouts::tests::show(&mut w, original);
    w.set_window((1000., 800.), None);
    let tree = w.tree();
    for node in tree.nodes() {
        w.win_mut().change(node, |change| {
            change.len = Some(350.);
            change.hidden = Some(false)
        });
    }
    let pair =
        Edit::ResizePair { first: ("left".into(), 380., Some(1400.)), second: ("right".into(), 320., Some(1300.)) };
    let failed = send(&mut w, pair.clone());
    assert_eq!(failed.changes.len(), 2);
    w.on_layout_copied(failed.id, Err(says::verification_failed().into()));
    assert!(w.previous_layout().is_none());
    assert_eq!(w.win().changed().len(), 4);
    commit(&mut w, pair);
    let saved = w.win().layout.shown().unwrap();
    let root = &serde_json::from_str::<serde_json::Value>(&saved.text).unwrap()["root"];
    for (i, (base, px)) in [(400, 380), (300, 320)].into_iter().enumerate() {
        let child = &root["children"][i];
        assert_eq!(child["size"], base);
        assert_eq!(child["narrow"][0]["size"], px);
        let change = w.win().change_of(&tree.nodes()[i]);
        assert_eq!(change.len, None);
        assert_eq!(change.hidden, Some(false));
    }
    assert_eq!(&**w.previous_layout().unwrap(), original);
    commit(&mut w, Edit::Undo(original.into()));
    assert_eq!(&*w.win().layout.shown().unwrap().text, original);
    assert!(w.previous_layout().is_none());
}

#[test]
fn a_duplicate_finishing_after_a_tab_switch_does_not_enter_live_editing() {
    let mut w = window();
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(crate::model::workspace::Section::Layouts);
    w.copy_layout(Copying::ToEdit, "desk").unwrap();
    w.run(Command::SelectTab(1), &[]).unwrap();
    assert_ne!(w.layout.stored_focus(), w.settings_tab);
    written(&mut w, &[]);
    assert_eq!(w.win().layout.showing(), "desk");
    assert!(!w.layouts.copies.editor.live);
}

#[test]
fn ordinary_duplicate_on_the_layouts_page_does_not_start_editing() {
    let mut w = window();
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(crate::model::workspace::Section::Layouts);
    w.run(Command::DuplicateLayout, &["desk".into()]).unwrap();
    written(&mut w, &[]);
    assert!(!w.layouts.copies.editor.live);
}

#[test]
fn browsing_returns_to_landing_even_after_a_layout_without_panes() {
    let mut w = window();
    hear(&mut w, &[("work", WORK)]);
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(crate::model::workspace::Section::Layouts);
    for name in ["yori", "focus", "agents", "yori", "work"] {
        w.switch_layout(name).unwrap();
        hear(&mut w, &[("work", WORK)]);
        assert!(!w.layouts.copies.editor.live, "{name}");
        assert_eq!(w.layout_overlay(), name == "agents", "{name}");
    }
}

#[test]
fn every_builtin_is_reserved_and_can_be_duplicated_to_edit() {
    for (name, text) in crate::model::layouts::built_ins() {
        let mut w = window();
        w.run(Command::Settings, &[]).unwrap();
        w.show_section(crate::model::workspace::Section::Layouts);
        w.switch_layout(name).unwrap();
        assert_eq!(w.win().layout.showing(), name);
        assert!(!w.editable_layout());
        assert!(w.copy_layout(Copying::ToEdit, &name.to_uppercase()).is_err());
        w.copy_layout(Copying::ToEdit, "desk").unwrap();
        assert_eq!(&*written(&mut w, &[]).text, text);
        assert!(w.editable_layout() && w.live_layout_editor(), "{name}");
    }
}
