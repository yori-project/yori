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
    assert!(mic.rect.right() <= plus.x && plus.right() <= s.strip.unwrap().x);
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
    let quick = |slot| s.hits.iter().find(|h| matches!(&h.target,Target::QuickAction(_,at) if *at==slot)).unwrap().rect;
    let at = |target| s.hits.iter().find(|h| h.target == target).unwrap().rect;
    let top = quick(PressedAt::TopBar);
    let bar = quick(PressedAt::PaneBar(pane));
    assert!(at(Target::NewTab).right() <= top.x && top.right() <= at(Target::Jump).x);
    assert!(at(Target::Split(pane)).right() <= bar.x && bar.right() <= at(Target::Close(pane)).x);
}
