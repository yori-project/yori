//! Workspace-level unit tests for quick actions and quick action groups
//! (running one with no id, the paste guard, menu fingerprints, draft-scoped
//! icons, hover and flyout state, and hidden-member group dimming).

use super::super::Workspace;
use super::spot::PressedAt;
use crate::model::keymap::{Keymap, Platform};
use crate::model::layout::Rect;
use crate::model::quick_actions::{ChosenIcon, Placed, QuickActions, RowAt, Surfaces, parse};
use crate::model::workspace::quick_actions::QuickPanel;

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
        mic_ready: false,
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
    let pane = w.layout.stored_focus().unwrap();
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
fn a_menu_that_changed_isnt_picked_from_and_an_icon_goes_only_to_the_draft_that_asked() {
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
    // A stale fingerprint is refused on group pick.
    let err = w.group_menu_pick_checked(Some((0, 0xdead_beef))).unwrap_err();
    assert!(err.contains("changed meanwhile"), "{err}");
    w.close_group_menu();

    let snippet = "[[action]]\nid = \"t\"\nlabel = \"T\"\nkind = \"snippet\"\nsnippet = \"s\"\n\n[surfaces]\npane_bar = [\"t\"]\n";
    let mut w = workspace_with(snippet);
    w.show_quick_panel(QuickPanel::Row(RowAt::top(Placed::Action("t".into()))));
    let number = w.quick_actions.draft.as_ref().unwrap().number;
    let icon = |w: &Workspace| w.quick_actions.draft.as_ref().unwrap().look().map(|(icon, _)| icon.clone());
    let before = icon(&w);
    w.on_action_icon_added(Ok("late.svg".into()), Some(number + 99));
    assert_eq!(icon(&w), before);
    w.on_action_icon_added(Ok("exact.svg".into()), Some(number));
    assert_eq!(icon(&w), Some(ChosenIcon::File("exact.svg".into())));
}
