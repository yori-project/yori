use super::*;

fn length(w: &Workspace) -> f32 {
    w.places().spot("list").unwrap().slot.w
}

#[test]
fn a_drag_is_there_at_the_next_launch_unless_the_file_says_otherwise_then() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    let at_first = length(&w);
    w.size_node(&"list".into(), 350.0);
    w.layout_changed = false;
    w.fold(&"list".into());
    assert!(w.layout_changed, "so that it is saved");
    w.unfold(&"list".into());
    let dragged = length(&w);

    let mut again = launched_again(&w);
    hear(&mut again, &[("work", WORK)]);
    assert_eq!(length(&again), dragged);
    // Edited while Yori wasn't running: that goes before the drag.
    let mut edited = launched_again(&again);
    hear(&mut edited, &[("work", &WORK.replace("300", "320"))]);
    assert_eq!(length(&edited), at_first + 20.0);
    // As the file was, the drag is no more.
    hear(&mut edited, &[("work", WORK)]);
    assert_eq!(length(&edited), at_first);
}

#[test]
fn the_changes_to_each_layout_come_back_in_their_own_window() {
    const STACK: &str = r#"{ "format": 1, "root": { "type": "row", "children": [
        { "type": "stack", "id": "lists", "size": 300, "drag-edge": "right", "narrow": [{ "below": 2000, "size": 240 }],
          "children": [{ "type": "machines" }, { "type": "agents" }] },
        { "type": "panes" }
    ] } }"#;
    let files = [("work", WORK), ("stack", STACK)];
    let mut w = window();
    pick(&mut w, "work", &files);
    w.size_node(&"list".into(), 350.0);
    pick(&mut w, "stack", &files);
    w.size_node(&"lists".into(), 280.0);
    w.turn_stack("lists".into(), "agents".into());
    let lists = |w: &Workspace| w.places().spot("lists").unwrap().slot.w;
    let (at_first, mut first) = (lists(&w), launched_again(&w));
    w.run(Command::NewWindow, &[]).unwrap();
    w.size_node(&"lists".into(), 250.0);
    let then = lists(&w);
    assert_ne!(then, at_first);
    w.run(Command::ResetLayout, &[]).unwrap();
    let mut second = launched_again(&w);

    hear(&mut first, &files);
    assert_eq!((lists(&first), first.places().spot("agents").is_some()), (at_first, true));
    pick(&mut first, "work", &files);
    assert_eq!(first.win().change_of(&first.tree().nodes()[1].clone()).len, Some(350.0));
    hear(&mut second, &files);
    assert_eq!(second.win().layout.showing(), "yori");
    pick(&mut second, "stack", &files);
    assert_eq!(lists(&second), then);
}

#[test]
fn so_many_changes_are_kept_and_the_layout_shown_longest_ago_goes_first() {
    let layout = |n: usize| {
        let nodes =
            (0..n).map(|i| format!(r#"{{ "type": "agents", "id": "n{i}", "size": 100, "drag-edge": "right" }}"#));
        let nodes: Vec<String> = nodes.collect();
        format!(
            r#"{{ "format": 1, "root": {{ "type": "row", "children": [{}, {{ "type": "panes" }}] }} }}"#,
            nodes.join(",")
        )
    };
    let (old, new) = (layout(300), layout(900));
    let files = [("old", old.as_str()), ("new", new.as_str())];
    let mut w = window();
    for (name, _) in files {
        pick(&mut w, name, &files);
        for node in w.tree().nodes().to_vec() {
            w.win_mut().change(&node, |change| change.len = Some(170.0));
        }
    }
    let kept = w.win().layout_changes(&w.layouts.yoris_layout);
    let of = |name: &str| kept.iter().filter(|(layout, _)| layout == name).count();
    assert_eq!((of("old"), of("new")), (99, 901));
}

#[test]
fn saving_over_the_layout_shown_leaves_no_drags_behind() {
    overwrite(Command::SaveLayoutAs, 0);
}

#[test]
fn duplicating_over_the_layout_shown_keeps_its_drags_only_once() {
    overwrite(Command::DuplicateLayout, 1);
}

fn overwrite(command: Command, remaining: usize) {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    w.size_node(&"list".into(), 350.0);
    let before = w.places().spot("list").unwrap().slot;
    w.run(command, &["work".into()]).unwrap();
    let request = w.layouts.copies.take_asked().pop().unwrap();
    use crate::model::layouts::{CopyResult, with_changes};
    w.on_layout_copied(request.id, Ok(CopyResult::Confirm(WORK.into())));
    w.answer(true);
    let file = w.layouts.copies.take_asked().pop().unwrap();
    let saved = with_changes(&file.text, &file.changes).unwrap();
    let text = saved.layout.text.clone();
    w.on_layout_copied(file.id, Ok(CopyResult::Written(saved)));
    assert_eq!(w.win().changed().len(), remaining);
    assert!(w.win().layout.others.iter().all(|other| other.layout != "work"));
    hear(&mut w, &[("work", &text)]);
    assert_eq!(w.win().changed().len(), remaining);
    assert_eq!(w.places().spot("list").unwrap().slot, before);
}

#[test]
fn yoris_hidden_blocks_survive_a_launch_until_reset() {
    let mut w = window();
    w.run(Command::HideBlock, &["sidebar".into()]).unwrap();
    let mut w = launched_again(&w);
    assert!(!shown(&w).contains(&"sidebar".into()));
    w.reset_layout();
    assert!(shown(&w).contains(&"sidebar".into()));
}

#[test]
fn case_only_rename_restores_the_same_changes() {
    let mut w = window();
    show(&mut w, WORK);
    w.size_node(&"list".into(), 355.);
    let before = length(&w);
    w.reset_layout();
    pick(&mut w, "test", &[("Test", WORK)]);
    assert_eq!(length(&w), before);
    assert_eq!(w.win().layout.showing(), "Test");
    assert!(w.layouts.found.file("test").is_some());
    assert_eq!(w.win().layout_changes(&w.layouts.yoris_layout).len(), 1);
}

#[test]
fn explicit_false_overrules_a_saved_hide() {
    let mut w = window();
    show(&mut w, WORK);
    w.run(Command::HideBlock, &["list".into()]).unwrap();
    let mut again = launched_again(&w);
    let visible = WORK.replace("\"agents\"", "\"agents\",\"hidden\":false");
    for view in [&mut w, &mut again] {
        hear(view, &[("test", &visible)]);
        assert!(view.places().spot("list").is_some());
    }
}
