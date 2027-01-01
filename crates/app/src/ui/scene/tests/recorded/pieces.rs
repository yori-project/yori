use super::app::{Drawer, Pointed};
use super::{fixture, scenes::select};
use crate::model::blocks::Block;
use crate::model::mic::MicHit;
use crate::model::theme::Theme;
use crate::model::workspace::tests::{far_shell, terminal};
use crate::ui::scene::{Item, Target};
use yori_client::{GitRead, TerminalState};

#[test]
fn branch_then_title_then_close_without_the_other_pane_controls() {
    let (mut w, build, pane) = far_shell(3);
    let mut far = terminal("far", TerminalState::Running);
    far.terminals[0].title = Some("building".into());
    far.terminals[0].folder = Some("/work".into());
    w.on_machine_sessions(&build, vec![far]);
    w.bar_turn(std::time::Instant::now());
    w.on_git_checked(&build, Ok(true));
    let status = yori_client::git::Status { root: "/work".into(), branch: Some("topic".into()), ..Default::default() };
    w.on_git_read(&build, std::path::Path::new("/work"), Ok(GitRead::Repository(status)));
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(&mut w, r#"{"format":1,"root":{"type":"panes","bar":["branch","title","close"]}}"#);
    let s = drawer.frame(&mut w, Pointed::default());
    let at = |target| s.hits.iter().find(|h| h.target == target).unwrap().rect;
    let title = s
        .items
        .iter()
        .find_map(|item| match item {
            Item::Text { x, text, .. } if text.text() == "building" => Some(*x),
            _ => None,
        })
        .unwrap();
    assert!(at(Target::Branch(pane)).right() <= title && title < at(Target::Close(pane)).x);
    assert!(!s.hits.iter().any(|h| matches!(h.target, Target::Split(_) | Target::SplitBrowser(_))));
}

#[test]
fn standalone_mic_and_no_jump() {
    let (mut w, build, _) = far_shell(3);
    w.machines.get_mut(&build).unwrap().mic_supported = true;
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"column","children":[
        {"type":"tabs","pieces":["mic","new-tab","tabs"]},{"type":"panes","bar":[]}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    let mic = s.hits.iter().find(|h| h.target == Target::Mic(MicHit::TopPill)).unwrap();
    let plus = s.new_tab.unwrap();
    assert!(mic.rect.right() < plus.x && plus.right() < s.strip.unwrap().x);
    assert!(
        s.items.iter().any(|item| matches!(item, Item::Rect { rect, border, .. } if *rect == mic.rect && border.a > 0))
    );
    assert!(s.jump.is_none());
    assert!(!s.hits.iter().any(|h| matches!(h.target, Target::PaneBar(_))));
}

#[test]
fn empty_sidebar_and_strip_leave_all_the_room_to_the_panes() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"column","padding":0,"children":[
        {"type":"tabs","pieces":[]},{"type":"machines","pieces":[]},{"type":"agents","pieces":[]},
        {"type":"panes"},{"type":"files","pieces":[]},{"type":"account","pieces":[]}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    for block in [Block::Tabs, Block::Machines, Block::Agents, Block::Files, Block::Account] {
        assert!(s.places.first(block).is_none(), "{block:?}");
    }
    assert_eq!(s.places.first(Block::Panes).unwrap().slot.h, w.win().window.1);
}

#[test]
fn custom_drop_priority_defaults_to_the_written_order() {
    for (priority, first) in [("", "split"), (r#","drop-order":["browser","split"]"#, "browser")] {
        let (mut w, _, _) = far_shell(3);
        let mut drawer = Drawer::new(Theme::dark(), &mut w);
        let text = r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes","min":0,"size":84,"bar":["split","browser","close"]PRIORITY},{"type":"empty"}]}}"#
            .replace("PRIORITY", priority);
        select(&mut w, &text);
        let s = drawer.frame(&mut w, Pointed::default());
        assert_eq!(s.bars[0].1, [first]);
    }
}

#[test]
fn folded_account_keeps_only_requested_buttons() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[
      {"type":"column","head":["collapse"],"folded":true,"children":[
        {"type":"machines"},{"type":"account","pieces":["settings"]}]},
      {"type":"panes"}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    assert!(s.hits.iter().any(|h| h.target == Target::Settings));
    assert!(!s.hits.iter().any(|h| h.target == Target::AddMachine));
}

#[test]
fn both_quick_action_tracks_use_their_own_slots() {
    use crate::model::quick_actions::{QuickActions, Surfaces, parse};
    use crate::model::workspace::quick_actions::PressedAt;
    let (mut w, _, pane) = far_shell(3);
    let parsed = parse(
        r#"
        [[action]]
        id="changes"
        label="Changes"
        kind="panel"
        panel="changes"
        [surfaces]
        pane_bar=["changes"]
        top_bar=["changes"]
    "#,
        &Surfaces::default(),
    )
    .unwrap();
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"column","children":[
      {"type":"tabs","pieces":["new-tab","quick-actions","jump"]},
      {"type":"panes","bar":["split","quick-actions","close"]}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    let quick =
        |slot| s.hits.iter().find(|h| matches!(&h.target, Target::QuickAction(_, at, _) if *at == slot)).unwrap().rect;
    let at = |target| s.hits.iter().find(|h| h.target == target).unwrap().rect;
    let top = quick(PressedAt::TopBar);
    let bar = quick(PressedAt::PaneBar(pane));
    assert!(at(Target::NewTab).right() < top.x && top.right() < at(Target::Jump).x);
    assert!(at(Target::Split(pane)).right() < bar.x && bar.right() < at(Target::Close(pane)).x);
    assert!(s.items.iter().any(|item| matches!(item, Item::Rect { rect, border, .. }
        if rect.y == top.y && rect.x < top.x && rect.right() > top.right() && border.a > 0)));
}

#[test]
fn a_head_without_a_card_draws_the_machine_and_account_once() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"column","card":false,"head":["collapse"],"children":[
        {"type":"machines"},{"type":"account","pieces":["avatar","settings"]}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    assert!(!s.places.sidebar().unwrap().draws.card);
    for target in [Target::Machine(fixture::this_machine()), Target::Settings, Target::ToggleSidebar] {
        assert_eq!(s.hits.iter().filter(|h| h.target == target).count(), 1, "{target:?}");
    }
    for label in ["This machine", "BO"] {
        let drawn = s.items.iter().filter(|item| matches!(item, Item::Text { text, .. } if text.text() == label));
        assert_eq!(drawn.count(), 1, "{label}");
    }
}

#[test]
fn a_narrow_bar_shortens_the_driver_and_keeps_the_action_and_close() {
    let (mut w, _, pane) = far_shell(3);
    let driver = crate::model::pane::driver_for_tests("a very long driver name", false, None);
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(driver);
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[
        {"type":"panes","min":0,"size":195,"bar":["driver","close"]},{"type":"empty"}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    let words = &s.bar_words.iter().find(|(id, _)| *id == pane).unwrap().1;
    assert!(words.contains('…') && words.ends_with("take"), "{words}");
    let at = |target| s.hits.iter().find(|h| h.target == target).unwrap().rect;
    assert!(at(Target::DriveLink(pane)).right() < at(Target::Close(pane)).x);
    assert!(at(Target::Close(pane)).right() <= at(Target::PaneBar(pane)).right());
}

#[test]
fn a_leading_spacer_keeps_its_width_when_the_hovered_tab_lifts() {
    use crate::ui::scene::StripDrag;
    let mut w = fixture::window();
    let tab = w.layout.active().unwrap().id;
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"column","children":[
        {"type":"tabs","pieces":["spacer","tabs","new-tab"]},{"type":"panes"}
    ]}}"#,
    );
    let before = drawer.frame(&mut w, Pointed { hover: Some(Target::CloseTab(tab)), ..Default::default() });
    let row = before.strip_row.unwrap();
    assert!(row.x > w.win().window.0 / 2.);
    drawer.dragging = Some(StripDrag::Tab { tab, x: row.right() - 10., grab: 5., out: None, foreign: false });
    let during = drawer.frame(&mut w, Pointed::default());
    assert_eq!(during.strip_row, Some(row));
    assert_eq!(during.new_tab, before.new_tab);
    assert!(during.strip_drop.is_some());
}

#[test]
fn an_empty_custom_strip_accepts_another_windows_tab_only_with_tabs() {
    use crate::model::keymap::{Keymap, Platform};
    for pieces in [r#"["new-tab","spacer","tabs"]"#, r#"["new-tab"]"#] {
        let mut w = crate::model::workspace::Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), None);
        assert!(w.layout.tabs().is_empty());
        let mut drawer = Drawer::new(Theme::dark(), &mut w);
        select(
            &mut w,
            &format!(
                r#"{{"format":1,"root":{{"type":"column","children":[
            {{"type":"tabs","pieces":{pieces}}},{{"type":"panes"}}
        ]}}}}"#
            ),
        );
        let s = drawer.frame(&mut w, Pointed::default());
        let plus = s.new_tab.unwrap();
        assert_eq!(s.strip_row.is_some_and(|r| r.w > 0. && r.x > plus.right()), pieces.contains("tabs"));
    }
}

#[test]
fn floating_strip_keeps_controls_inside_the_card_and_the_top_draggable() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"column","padding":12,"head":["collapse"],"children":[
        {"type":"tabs","pieces":["spacer","new-tab","jump"]},{"type":"panes"}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    let band = s.places.first(Block::Tabs).unwrap().content;
    let jump = s.jump.unwrap().0;
    assert!(jump.right() <= band.right() - crate::ui::chrome::STRIP_PADDING);
    assert!(s.new_tab.unwrap().right() < jump.x);
    assert_eq!(s.hit(jump.x, 0.).unwrap().target, Target::MoveWindow);
    let button = s.hits.iter().find(|h| h.target == Target::ToggleSidebar).unwrap().rect;
    assert_eq!(s.hit(button.x + 1., button.y + 1.).unwrap().target, Target::ToggleSidebar);
    assert!(
        s.items.iter().any(|item| matches!(item, Item::Rect { rect, border, .. } if *rect == jump && border.a > 0))
    );
}

#[test]
fn quick_actions_fold_to_a_menu_when_there_are_no_tabs_to_shrink() {
    use crate::model::quick_actions::{QuickActions, Surfaces, parse};
    let (mut w, _, _) = far_shell(3);
    let mut file = String::new();
    let mut names = Vec::new();
    for i in 0..10 {
        file.push_str(&format!(
            "[[action]]\nid=\"action{i}\"\nlabel=\"Panel {i}\"\nkind=\"panel\"\npanel=\"changes\"\n"
        ));
        names.push(format!("action{i}"));
    }
    file.push_str(&format!("[surfaces]\ntop_bar={names:?}"));
    let parsed = parse(&file, &Surfaces::default()).unwrap();
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[
        {"type":"tabs","min":0,"size":260,"pieces":["quick-actions","jump"]},{"type":"panes"}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    assert!(s.hits.iter().any(|h| matches!(h.target, Target::MoreActions(..))));
    assert!(s.jump.is_some());
}

#[test]
fn only_the_sidebar_collapse_button_shows_the_sidebar_binding() {
    use crate::model::commands::Command;
    let mut w = fixture::window();
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[
        {"type":"column","head":["collapse"],"children":[{"type":"machines"}]},
        {"type":"column","id":"other","head":["collapse"],"children":[{"type":"panes"}]}
    ]}}"#,
    );
    let s = drawer.frame(&mut w, Pointed::default());
    let label = |target| s.hits.iter().find(|h| h.target == target).unwrap().label.text();
    assert!(label(Target::ToggleSidebar).contains(&w.keymap.label(Command::ToggleSidebar).unwrap()));
    assert_eq!(label(Target::TurnFold("other".into())), "Collapse");
}
