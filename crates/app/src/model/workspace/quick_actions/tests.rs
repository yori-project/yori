//! Workspace-level unit tests for quick actions and quick action groups
//! (H2 un-id'd Jump run, H3 queued ops, H4 paste_reading guard, M1 menu
//! fingerprints, M5 group conversion check, M6 draft-scoped icons, hover &
//! flyout state, and hidden-member group dimming).

use super::super::Workspace;
use super::spot::PressedAt;
use crate::model::keymap::{Keymap, Platform};
use crate::model::layout::Rect;
use crate::model::quick_actions::{
    ActionKind, Builtin, Change, ChosenIcon, Definition, Does, Glyph, Machines, Panel, Placed, QuickActions,
    QuickStart, Surface, Surfaces, Tint, parse,
};
use crate::model::workspace::{MoveTo, QuickOp};

pub(super) fn workspace_with(toml: &str) -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "macbook".into(), None);
    let local = w.machines.local_id().clone();
    w.on_this_machine(local, "macbook".into());
    w.on_connected();
    let parsed = parse(toml, &Surfaces::default()).unwrap();
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
    w
}

#[test]
fn unidd_action_runs_via_quick_action_run_id_h2() {
    let mut w = workspace_with("[[action]]\nlabel = \"Open settings\"\nkind = \"panel\"\npanel = \"settings\"\n");
    let handle = w.quick_actions.file.actions[0].handle.clone();
    assert!(handle.starts_with('~'));
    let res = w.run_quick_action_id(&[handle]);
    assert!(res.is_ok(), "{res:?}");
    assert!(w.settings_tab.is_some());
}

#[test]
fn rapid_moves_and_ops_queue_in_order_without_undoing_h3() {
    let toml = "\
[[action]]
id = \"a\"
label = \"A\"
kind = \"panel\"
panel = \"settings\"

[[action]]
id = \"b\"
label = \"B\"
kind = \"panel\"
panel = \"agents\"

[[action]]
id = \"c\"
label = \"C\"
kind = \"panel\"
panel = \"worktrees\"

[surfaces]
pane_bar = [\"a\", \"b\", \"c\"]
";
    let mut w = workspace_with(toml);
    let a = Placed::Action("a".into());
    // Press MoveDown twice rapidly while first write is in flight.
    w.quick_action_op(QuickOp::Move { surface: Surface::PaneBar, placed: a.clone(), to: MoveTo::Step(1) });
    assert!(w.quick_actions.is_writing());
    w.quick_action_op(QuickOp::Move { surface: Surface::PaneBar, placed: a.clone(), to: MoveTo::Step(1) });
    assert_eq!(w.quick_actions.pending_ops.len(), 1);

    // Apply first write (a moves 0 -> 1: [b, a, c]).
    let Change::Arrange { after, .. } = w.quick_actions.take_change().unwrap() else { panic!("expected Arrange") };
    assert_eq!(after, vec![Placed::Action("b".into()), a.clone(), Placed::Action("c".into())]);
    let reloaded =
        parse(&toml.replace("[\"a\", \"b\", \"c\"]", "[\"b\", \"a\", \"c\"]"), &Surfaces::default()).unwrap();
    w.quick_actions.file.surfaces = reloaded.surfaces;
    w.on_quick_actions_changed(Ok(()));

    // Second queued move now runs against [b, a, c] -> [b, c, a]!
    assert!(w.quick_actions.is_writing());
    let Change::Arrange { after, .. } = w.quick_actions.take_change().unwrap() else { panic!("expected Arrange") };
    assert_eq!(after, vec![Placed::Action("b".into()), Placed::Action("c".into()), a]);
}

#[test]
fn paste_reading_blocks_pane_send_snippet_h4() {
    let mut w = workspace_with(
        "[[action]]\nid = \"s\"\nlabel = \"Send\"\nkind = \"snippet\"\nsnippet = \"snip\"\nin_pane = \"send\"\n",
    );
    w.snippets.list.push(crate::model::snippets::Snippet {
        handle: "snip".into(),
        name: "Snip".into(),
        command: "echo hi".into(),
        targeting: Default::default(),
    });
    let local = w.machines.local_id().clone();
    let term = yori_client::Terminal {
        id: yori_client::TerminalId::new("t1"),
        session: yori_client::SessionId::new("s1"),
        name: "sh".into(),
        command: "/bin/sh".into(),
        title: None,
        size: yori_client::Size::new(80, 24),
        folder: None,
        state: yori_client::TerminalState::Running,
        driver: None,
        watchers: Vec::new(),
        keep: false,
        program: None,
        started_by: None,
        agent: None,
        parent: None,
        conversation: None,
        ports: Vec::new(),
    };
    let session = yori_client::Session {
        id: yori_client::SessionId::new("s1"),
        name: "work".into(),
        terminals: vec![term],
        role: yori_client::Role::Owner,
        shared: false,
        structure: yori_client::Structure::default(),
    };
    w.on_sessions(vec![session]);
    w.open_terminal(local.as_str(), "s1", "t1").unwrap();
    let pane = w.layout.focused().unwrap();
    w.panes.get_mut(&pane).unwrap().status = crate::model::pane::Status::Live;
    w.set_paste_reading(true);
    let err = w.run_quick_action(&Placed::Action("s".into()), &PressedAt::PaneBar(pane)).unwrap_err();
    assert!(err.contains("paste"), "{err}");
}

#[test]
fn group_hover_pin_and_hidden_members() {
    let toml = "\
[[action]]
id = \"s\"
label = \"Settings\"
kind = \"panel\"
panel = \"settings\"

[[action]]
id = \"other_host\"
label = \"Only remote\"
kind = \"panel\"
panel = \"settings\"
machines = [\"build\"]

[[action]]
id = \"g1\"
label = \"Tools\"
kind = \"group\"
items = [\"s\", \"builtin:new-terminal\"]

[[action]]
id = \"g2\"
label = \"More tools\"
kind = \"group\"
items = [\"builtin:copy-path\"]

[[action]]
id = \"g_hidden\"
label = \"Hidden\"
kind = \"group\"
items = [\"other_host\"]

[surfaces]
new_tab_menu = [\"g1\", \"g_hidden\"]
";
    let mut w = workspace_with(toml);
    let local = w.machines.local_id().clone();
    let at = PressedAt::NewTabMenu(local.clone());
    let anchor = Rect::new(20.0, 20.0, 34.0, 26.0);

    // Hidden-member group is dimmed on this machine.
    let nt_rows = w.new_tab_rows(&local);
    let hidden_row = nt_rows.iter().find(|r| r.name == "Hidden").unwrap();
    assert!(hidden_row.dimmed.as_deref().is_some_and(|d| d.contains("no actions")), "{hidden_row:?}");

    // Hover opens unpinned; switching to g2 replaces it; close_hover closes unpinned.
    w.hover_group_menu("g1".into(), at.clone(), anchor);
    assert!(w.win().quick_group.as_ref().is_some_and(|g| g.id == "g1" && !g.pinned));
    w.hover_group_menu("g2".into(), at.clone(), anchor);
    assert!(w.win().quick_group.as_ref().is_some_and(|g| g.id == "g2" && !g.pinned));
    w.close_hover_group_menu();
    assert!(w.win().quick_group.is_none());

    // Clicking pins it; close_hover_group_menu leaves pinned open.
    w.toggle_group_menu("g1".into(), at, anchor);
    assert!(w.win().quick_group.as_ref().is_some_and(|g| g.id == "g1" && g.pinned));
    w.close_hover_group_menu();
    assert!(w.win().quick_group.is_some());
}

#[test]
fn group_fingerprint_conversion_and_draft_icon_guards() {
    let toml = "\
[[action]]
id = \"s\"
label = \"Settings\"
kind = \"panel\"
panel = \"settings\"

[[action]]
id = \"g1\"
label = \"Tools\"
kind = \"group\"
items = [\"s\", \"builtin:new-terminal\"]
";
    let mut w = workspace_with(toml);
    let local = w.machines.local_id().clone();
    w.toggle_group_menu("g1".into(), PressedAt::NewTabMenu(local), Rect::new(20.0, 20.0, 34.0, 26.0));
    // M1: stale fingerprint is refused on group pick.
    let err = w.group_menu_pick_checked(Some((0, 0xdead_beef))).unwrap_err();
    assert!(err.contains("changed meanwhile"), "{err}");
    w.close_group_menu();

    // M5: converting a group member (`s`) into a group names parent group `Tools`.
    let s_action = w.quick_actions.file.find("s").unwrap().clone();
    w.start_quick_action_draft(QuickStart::Edit(s_action));
    w.change_quick_action_draft(|d| {
        d.set_kind(ActionKind::Group);
        d.add_group_item(Placed::Builtin(Builtin::CopyPath));
    });
    w.save_quick_action_draft(false);
    let err = w.quick_actions.draft.as_ref().and_then(|d| d.error.as_deref()).unwrap_or("");
    assert!(err.contains("Tools"), "{err}");

    // M6: stale draft icon result is dropped.
    let cur_num = w.quick_actions.draft.as_ref().unwrap().number;
    w.on_action_icon_added(Ok("late.svg".into()), Some(cur_num + 99));
    assert_ne!(w.quick_actions.draft.as_ref().unwrap().icon, ChosenIcon::File("late.svg".into()));
    w.on_action_icon_added(Ok("exact.svg".into()), Some(cur_num));
    assert_eq!(w.quick_actions.draft.as_ref().unwrap().icon, ChosenIcon::File("exact.svg".into()));

    let _ = Definition {
        label: "x".into(),
        does: Does::Group { items: vec![], icon: ChosenIcon::Glyph(Glyph::Bolt), tint: Tint::Lime },
        machines: Machines::Every,
    };
    let _ = Panel::Settings;
}
