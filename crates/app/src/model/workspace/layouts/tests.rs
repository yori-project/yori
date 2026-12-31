mod block_geometry;
mod changes;
mod empty_groups;
mod visibility;

use super::super::Effect;
use super::super::tests::{T, connected, terminal};
use super::*;
use crate::model::commands::Command;
use crate::model::layouts::read;
use yori_client::TerminalState;

pub(super) const SIDE: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"panes","id":"left","size":360},{"type":"panes","id":"right"}
]}}"#;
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

/// The current window of `w` alone, as the next launch reads it from the disk.
fn launched_again(w: &Workspace) -> T {
    let mut saved = w.saved();
    saved.windows.retain(|window| window.id == w.layout.current().to_string());
    let saved = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    connected(Some(saved), vec![terminal("a", TerminalState::Running)])
}

/// A window with one terminal.
fn window() -> T {
    connected(None, vec![terminal("a", TerminalState::Running)])
}

pub(super) fn show_here(w: &mut Workspace, tab: crate::model::layout::TabId) {
    w.layout.select(w.layout.current(), tab);
    w.relayout();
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
fn switch_layout_opens_a_searchable_list_in_jump_anywhere() {
    use crate::model::jump::Target;
    let mut w = window();
    hear(&mut w, &[("work", WORK), ("home", LISTS)]);
    let items = w.jump_items();
    assert!(!items.iter().any(|item| matches!(item.target, Target::Layout(_))));
    assert!(items.iter().any(|item| item.target.id() == "layout.reset"));
    w.run(Command::Jump, &[]).unwrap();
    let jump = w.win_mut().jump.as_mut().unwrap();
    jump.type_text("switch layout", &[]);
    assert_eq!(jump.selected_item().unwrap().target, Target::Command(Command::SwitchLayout));
    w.run(Command::SwitchLayout, &[]).unwrap();
    let jump = w.win_mut().jump.as_mut().unwrap();
    assert_eq!(jump.query, "");
    assert_eq!(jump.hint().in_english(), "Search layouts…");
    let rows: Vec<_> = (0..jump.results.len()).map(|i| jump.result(i).unwrap().title.text()).collect();
    assert_eq!(rows, ["Yori", "Focus", "Agents", "Scene", "Zen Cockpit", "Command Deck", "Glass", "work", "home"]);
    assert_eq!(jump.result(0).unwrap().detail.as_ref().unwrap().text(), "current");
    assert!(jump.result(1).unwrap().detail.is_none());
    jump.type_text("WRK", &[]);
    assert_eq!(jump.results.len(), 1);
    let (command, args) = jump.selected_item().unwrap().target.as_command().unwrap();
    assert_eq!(command, Command::SwitchLayout);
    assert_eq!(args, ["work"]);
    w.run(command, &args).unwrap();
    hear(&mut w, &[("work", WORK)]);
    assert_eq!(w.win().layout.showing(), "work");
    let why = w.run(command, &["one".into(), "two".into()]).unwrap_err();
    assert!(why.in_english().contains("layout.switch [name]"));
    assert_eq!(w.win().layout.showing(), "work");
}

#[test]
fn focus_and_agents_give_room_back_as_the_window_widens() {
    for layout in ["focus", "agents"] {
        let mut w = window();
        w.switch_layout(layout).unwrap();
        let mut widths = Vec::new();
        for width in (300u16..=1200).step_by(20).rev() {
            w.win_mut().window.0 = width as f32;
            let places = w.outside();
            let area = places.spot(if layout == "focus" { "panes" } else { "picked" }).unwrap().content;
            assert!(area.w > 0.0 && area.right() <= width as f32);
            if let Some(list) = places.get("agents") {
                let size = list.spot.unwrap().slot.right() - places.drawn[0].spot.unwrap().content.x;
                assert!(size <= 320.0, "width {width}, size {size}");
                if width == 1200 {
                    assert_eq!(size, 320.0);
                    assert!(list.edge().is_some());
                }
                if width == 300 {
                    assert!(list.folded);
                }
            } else {
                assert_eq!(layout, "focus");
                assert_eq!(places.drawn.len(), 1);
            }
            widths.push((width, area));
        }
        for (width, before) in widths.into_iter().rev() {
            w.win_mut().window.0 = width as f32;
            assert_eq!(w.outside().spot(if layout == "focus" { "panes" } else { "picked" }).unwrap().content, before);
        }
        let saved = w.saved();
        let again = connected(Some(saved), vec![terminal("a", TerminalState::Running)]);
        assert_eq!(again.win().layout.showing(), layout);
        assert!(again.layouts_in_use().is_empty());
    }
}

#[test]
fn a_stack_with_no_names_can_still_turn_in_jump_anywhere() {
    let mut w = window();
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"stack","switcher":"none","children":[
        {"type":"agents","id":"list"},{"type":"panes","id":"work"}
    ]}}"#,
    );
    assert!(w.outside().spot("list").is_some());
    assert!(w.keyboard_pane().is_none());
    let item = w.jump_items().into_iter().find(|i| i.target.kind() == "stack" && i.target.id() == "work").unwrap();
    let (command, args) = item.target.as_command().unwrap();
    w.run(command, &args).unwrap();
    assert!(w.outside().spot("work").is_some());
    assert!(w.keyboard_pane().is_some());
}

#[test]
fn opening_chat_turns_a_stack_to_its_panel() {
    let (mut w, _) = super::super::tests::connected_one();
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes"},{"type":"stack","size":360,"children":[{"type":"agents"},{"type":"chat"}]}
    ]}}"#,
    );
    assert!(w.outside().spot("agents").is_some());
    w.run(Command::Chat, &[]).unwrap();
    assert!(w.outside().spot("chat").is_some());
    assert!(w.outside().spot("agents").is_none());
}

#[test]
fn a_late_contrast_notice_is_saved_only_for_a_pick() {
    let mut w = window();
    assert!(!w.warn_contrast());
    pick(&mut w, "work", &[("work", WORK)]);
    w.layout_changed = false;
    assert!(w.warn_contrast());
    assert!(w.layout_changed);
    assert!(!w.warn_contrast());
}

#[test]
fn the_layout_search_scrolls_through_every_match_and_refreshes_in_place() {
    use crate::model::jump::{SHOWN, VISIBLE};
    let mut w = window();
    let built_in = w.layout_names().count();
    let count = SHOWN + 5;
    let names = (0..count).map(|i| format!("custom-{i:02}")).collect();
    w.layouts_read(Found { names, files: vec![] });
    w.run(Command::SwitchLayout, &["scene".into()]).unwrap();
    w.run(Command::SwitchLayout, &[]).unwrap();
    let jump = w.win_mut().jump.as_mut().unwrap();
    assert_eq!(jump.result(3).unwrap().detail.as_ref().unwrap().text(), "current");
    jump.scroll(isize::MAX);
    assert_eq!(jump.top, count + built_in - VISIBLE);
    jump.type_text("custom", &[]);
    assert_eq!((jump.top, jump.results.len()), (0, count));
    jump.step(-1);
    assert_eq!((jump.top, jump.selected), (count - VISIBLE, Some(count - 1)));
    jump.step(1);
    assert_eq!((jump.top, jump.selected), (0, Some(0)));
    jump.scroll(3);
    assert!(jump.selected_item().is_none(), "Enter cannot pick a row scrolled away");
    jump.step(1);
    assert_eq!(jump.selected, Some(3));
    w.refresh_jump();
    let jump = w.win_mut().jump.as_mut().unwrap();
    assert_eq!(jump.top, 3);
    assert_eq!(jump.selected_item().unwrap().title.text(), "custom-03");
    hear(&mut w, &[("custom-new", WORK), ("other", WORK)]);
    w.refresh_jump();
    let jump = w.win_mut().jump.as_mut().unwrap();
    assert_eq!((jump.top, jump.results.len()), (0, 1));
    assert_eq!(jump.result(0).unwrap().title.text(), "custom-new");
    assert!(jump.selected_item().is_none(), "the selected layout disappeared");
    jump.scroll(isize::MIN);
    assert_eq!(jump.top, 0);
}
