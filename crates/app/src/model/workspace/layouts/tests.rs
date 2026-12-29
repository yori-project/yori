use super::super::Effect;
use super::super::tests::{T, connected, terminal};
use super::*;
use crate::model::commands::Command;
use crate::model::layouts::read;
use yori_client::TerminalState;

const WORK: &str = r#"{ "format": 1, "root": { "type": "row", "children": [
    { "type": "panes" }, { "type": "agents", "id": "list", "size": 300, "drag-edge": "left" }
] } }"#;
const LISTS: &str =
    r#"{ "format": 1, "root": { "type": "column", "children": [{ "type": "agents" }, { "type": "account" }] } }"#;
const BROKEN: &str = r#"{ "format": 1, "root": { "type": "panes", "size": 4 } }"#;

/// What the config thread says when the folder has the layouts `files`.
fn folder(w: &Workspace, files: &[(&str, &str)]) -> Found {
    let mut found = Found { names: files.iter().map(|(name, _)| (*name).into()).collect(), files: Vec::new() };
    found.use_only(w.layouts_in_use());
    for file in &mut found.files {
        if let Some((_, text)) = files.iter().find(|(name, _)| *name == file.name) {
            file.text = Some((*text).into());
            file.says = read(text).map(Arc::new);
        }
    }
    found
}

/// The folder has `files` now, and is read.
pub(in crate::model::workspace) fn hear(w: &mut Workspace, files: &[(&str, &str)]) {
    let found = folder(w, files);
    w.layouts_read(found);
}

/// `name` picked in Jump anywhere, and its file read.
fn pick(w: &mut Workspace, name: &str, files: &[(&str, &str)]) {
    hear(w, files);
    w.run(Command::SwitchLayout, &[name.into()]).unwrap();
    hear(w, files);
}

/// The names of the nodes shown.
pub(in crate::model::workspace) fn shown(w: &Workspace) -> Vec<String> {
    w.places().drawn.iter().map(|place| place.id.as_str().to_string()).collect()
}

fn card(w: &Workspace) -> Option<String> {
    w.win().layout_card.as_ref().map(|card| card.title().in_english())
}

/// A window with one terminal.
fn window() -> T {
    connected(None, vec![terminal("a", TerminalState::Running)])
}

/// `w` shows a layout whose file says `text`.
pub(in crate::model::workspace) fn show(w: &mut Workspace, text: &str) {
    pick(w, "test", &[("test", text)]);
    assert_eq!((w.win().layout.showing(), card(w)), ("test", None));
}

#[test]
fn a_layout_is_shown_once_its_file_is_read_and_is_this_windows_alone() {
    let mut w = window();
    hear(&mut w, &[("work", WORK)]);
    let first = w.layout.current();
    w.run(Command::NewWindow, &[]).unwrap();
    w.run(Command::SwitchLayout, &["WORK".into()]).unwrap();
    assert!(shown(&w).contains(&"sidebar".into()), "as it was, until the file is read");
    assert_eq!(w.layouts_in_use(), ["work"]);
    hear(&mut w, &[("work", WORK)]);
    assert_eq!(shown(&w), ["row", "panes", "list"]);
    w.enter(first);
    assert!(shown(&w).contains(&"sidebar".into()), "the other window keeps its own");
    // A second window going by it has it at once.
    w.run(Command::SwitchLayout, &["work".into()]).unwrap();
    assert_eq!(shown(&w), ["row", "panes", "list"]);
    w.run(Command::SwitchLayout, &["yori".into()]).unwrap();
    assert!(shown(&w).contains(&"sidebar".into()));
    let why = w.run(Command::SwitchLayout, &["nope".into()]).unwrap_err().in_english();
    assert_eq!(why, "No layout is called nope");
}

#[test]
fn a_saved_file_applies_and_a_wrong_one_changes_nothing_and_is_said_once() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    let tree = w.tree();
    hear(&mut w, &[("work", BROKEN)]);
    assert_eq!(w.tree(), tree, "the last one that worked");
    assert_eq!(card(&w).as_deref(), Some("Your layout work has a mistake"));
    w.win_mut().layout_card = None;
    hear(&mut w, &[("work", BROKEN)]);
    assert_eq!(card(&w), None, "closed, it comes back only for another mistake");
    hear(&mut w, &[("work", "{")]);
    assert!(card(&w).is_some());
    hear(&mut w, &[]);
    let said = w.win().layout_card.as_ref().unwrap().sentence().in_english();
    assert_eq!(said, "its file `layout.json` isn't there");
    assert_eq!(w.tree(), tree);
    hear(&mut w, &[("work", LISTS)]);
    assert_eq!((shown(&w), card(&w)), (vec!["column".into(), "account".into()], None), "mended");
}

#[test]
fn a_wrong_file_picked_leaves_the_layout_there_was() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK), ("bad", BROKEN)]);
    pick(&mut w, "bad", &[("work", WORK), ("bad", BROKEN)]);
    assert_eq!((w.win().layout.name.as_str(), w.win().layout.showing()), ("work", "work"));
    assert_eq!(card(&w).as_deref(), Some("Your layout bad has a mistake"));
    assert_eq!(w.layouts_in_use(), ["work"], "its file isn't gone by");
}

#[test]
fn a_window_comes_back_with_its_layout_or_with_yoris_until_the_file_is_right() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    let saved = w.saved();
    assert_eq!(saved.windows[0].layout.as_deref(), Some("work"));
    let mut w = connected(Some(saved), vec![terminal("a", TerminalState::Running)]);
    assert_eq!(w.layouts_in_use(), ["work"]);
    hear(&mut w, &[("work", BROKEN)]);
    assert!(shown(&w).contains(&"sidebar".into()) && card(&w).is_some());
    assert_eq!(w.saved().windows[0].layout.as_deref(), Some("work"), "the pick is kept");
    hear(&mut w, &[("work", WORK)]);
    assert_eq!((shown(&w).len(), card(&w)), (3, None));
}

#[test]
fn the_persons_changes_stay_with_their_layout_until_its_file_says_otherwise() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    let len = |w: &Workspace| w.places().spot("list").unwrap().slot.w;
    let list = |w: &Workspace| w.tree().walk().find(|node| node.id.as_str() == "list").unwrap().clone();
    let node = list(&w);
    let at_first = len(&w);
    w.win_mut().change(&node, |change| change.len = Some(350.0));
    let dragged = len(&w);
    assert_ne!(dragged, at_first);
    w.run(Command::ResetLayout, &[]).unwrap();
    pick(&mut w, "work", &[("work", WORK)]);
    assert_eq!(len(&w), dragged, "kept while another layout showed");
    // Another part of the file edited, then the size itself.
    hear(&mut w, &[("work", &WORK.replace(r#""panes""#, r#""panes", "min": 100"#))]);
    assert_eq!(len(&w), dragged);
    hear(&mut w, &[("work", &WORK.replace("300", "320"))]);
    assert_eq!(len(&w), at_first + 20.0);
}

#[test]
fn the_reset_brings_yoris_layout_back_with_its_blocks_whatever_was_hidden() {
    let mut w = window();
    let main = w.tree().walk().find(|node| node.id.as_str() == "main").unwrap().clone();
    w.win_mut().change(&main, |change| change.hidden = Some(true));
    assert!(!shown(&w).contains(&"panes".into()));
    pick(&mut w, "work", &[("work", WORK)]);
    w.reset_layout();
    assert!(shown(&w).contains(&"panes".into()));
    assert_eq!(w.saved().windows[0].layout, None, "at the next launch too");
}

#[test]
fn a_switch_closes_menus_ends_nothing_and_asks_nothing_of_a_terminal_but_its_size() {
    let mut w = window();
    w.effects.clear();
    let pane = w.layout.stored_focus().unwrap();
    let status = w.panes[&pane].status.clone();
    w.open_pane_menu(pane, (4.0, 4.0), None);
    w.win_mut().jump = None;
    pick(&mut w, "work", &[("work", WORK)]);
    assert!(w.win().pane_menu.is_none());
    show(&mut w, LISTS);
    w.reset_layout();
    assert!(w.effects.iter().all(|effect| matches!(effect, Effect::Resize { .. })), "{:?}", w.effects);
    assert_eq!(w.panes[&pane].status, status);
}

#[test]
fn a_new_window_has_the_layout_of_the_one_it_came_from() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    w.run(Command::NewWindow, &[]).unwrap();
    assert_eq!((w.win().layout.showing(), shown(&w).len()), ("work", 3));
}

#[test]
fn another_look_measures_every_layout_again() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    w.use_look(LookNumbers { inset: 20.0, ..LookNumbers::default() });
    assert_eq!(w.places().spot("panes").unwrap().content.x, 20.0);
}

#[test]
fn every_layout_has_its_row_in_jump_anywhere() {
    let mut w = window();
    hear(&mut w, &[("work", WORK), ("home", LISTS)]);
    let rows: Vec<String> =
        w.jump_items().iter().filter(|item| item.target.kind() == "layout").map(|item| item.target.id()).collect();
    assert_eq!(rows, ["yori", "work", "home"]);
    assert!(w.jump_items().iter().any(|item| item.target.id() == "layout.reset"));
}

/// The current window of `w` alone, as the next launch reads it from the disk.
fn launched_again(w: &Workspace) -> T {
    let mut saved = w.saved();
    saved.windows.retain(|window| window.id == w.layout.current().to_string());
    let saved = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    connected(Some(saved), vec![terminal("a", TerminalState::Running)])
}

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
fn picking_a_layout_that_hides_presence_says_so_once_even_across_launches() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WORK)]);
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("microphone"));
    w.reset_layout();
    pick(&mut w, "work", &[("work", WORK)]);
    assert_eq!(w.win().layout_notice, None);
    let mut w = launched_again(&w);
    pick(&mut w, "work", &[("work", WORK)]);
    assert_eq!(w.win().layout_notice, None);
    pick(&mut w, "lists", &[("lists", LISTS)]);
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("driving"));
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
fn window_buttons_clear_the_pane_header_even_below_a_short_sibling() {
    use crate::model::{layout::Rect, sidebar_top};
    for root in [
        r#"{"type":"panes"}"#,
        r#"{"type":"column","padding":10,"children":[{"type":"panes"}]}"#,
        r#"{"type":"column","padding":0,"children":[{"type":"tabs","size":24},{"type":"panes","gap":0}]}"#,
    ] {
        let mut w = window();
        show(&mut w, &format!(r#"{{"format":1,"root":{root}}}"#));
        let before = w.outside().spot("panes").unwrap();
        w.win_mut().window_buttons = Some(Rect::new(18.0, 21.0, 68.0, 14.0));
        let room = sidebar_top::buttons_room(w.win()).unwrap();
        let after = w.outside().spot("panes").unwrap();
        assert_eq!(after.slot, before.slot);
        assert_eq!(after.content.bottom(), before.content.bottom());
        assert_eq!(after.content.y, before.content.y.max(room.bottom()), "{root}");
        w.win_mut().window_buttons = None;
        assert_eq!(w.outside().spot("panes"), Some(before));
    }
}

#[test]
fn window_buttons_leave_yoris_panes_in_place_with_the_sidebar_open_or_folded() {
    use crate::model::layout::Rect;
    let check = |w: &mut Workspace| {
        let panes = w.outside().spot("panes").unwrap();
        w.win_mut().window_buttons = Some(Rect::new(18.0, 21.0, 68.0, 14.0));
        assert_eq!(w.outside().spot("panes"), Some(panes));
        w.win_mut().window_buttons = None;
    };
    let mut w = window();
    check(&mut w);
    w.close_sidebar();
    check(&mut w);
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

const STACKED: &str = r#"{"format":1,"root":{"type":"stack","switcher":"top","children":[{"type":"agents"},{"type":"tabs"},{"type":"panes"}]}}"#;

#[test]
fn inactive_stack_entries_do_not_show_presence() {
    let mut w = window();
    show(&mut w, STACKED);
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("driving"));
}

#[test]
fn hidden_stack_children_leave_the_switcher() {
    for id in ["agents", "tabs"] {
        let mut w = window();
        show(&mut w, STACKED);
        w.run(Command::HideBlock, &[id.into()]).unwrap();
        let places = w.places();
        let stack = places.get("stack").unwrap();
        assert_eq!(places.nodes_of(stack).count(), 2);
        assert!(places.get(id).is_none());
        assert!(places.get("panes").is_some());
    }
}

#[test]
fn top_controls_start_beside_the_window_buttons() {
    for inset in [0., 10.] {
        for text in [STACKED, r#"{"format":1,"root":{"type":"tabs"}}"#] {
            let mut w = window();
            w.use_look(LookNumbers { inset, ..Default::default() });
            show(&mut w, text);
            w.win_mut().window_buttons = Some(crate::model::layout::Rect::new(10., 6., 75., 16.));
            let places = w.outside();
            let first = &places.drawn[0];
            let band = first.switcher.unwrap_or(first.spot.unwrap().content);
            assert!(band.x >= 85., "{band:?}");
        }
    }
}

#[test]
fn fully_covered_tabs_do_not_show_the_microphone() {
    let mut w = window();
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"column","children":[
        {"type":"tabs","floats":[{"type":"agents","width":{"share":1},"height":{"share":1}}]},
        {"type":"panes"}
    ]}}"#,
    );
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("microphone"));
}
