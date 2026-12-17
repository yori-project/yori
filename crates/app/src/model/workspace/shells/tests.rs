use super::*;
use crate::model::commands::Command;
use crate::model::keymap::{Keymap, Platform};
use crate::model::sidebar::Row;
use yori_client::{Role, Session, SessionId, Size, Structure, Terminal, TerminalState};

fn make_terminal(id: &str, name: &str, parent: Option<&str>, state: TerminalState) -> Terminal {
    Terminal {
        id: TerminalId::new(id),
        session: SessionId::new("s1"),
        name: name.to_string(),
        folder: None,
        command: "zsh".to_string(),
        title: None,
        size: Size::new(80, 24),
        state,
        driver: None,
        watchers: Vec::new(),
        keep: false,
        program: None,
        started_by: None,
        agent: None,
        parent: parent.map(TerminalId::new),
        conversation: None,
        ports: Vec::new(),
    }
}

fn workspace_with_helpers(helpers: Vec<Terminal>) -> (Workspace, PaneId) {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "here".into(), None);
    let local = w.machines.local_id().clone();
    w.on_this_machine(local.clone(), "here".into());
    w.on_connected();
    let mut terminals = vec![make_terminal("parent", "agent", None, TerminalState::Running)];
    terminals.extend(helpers);
    let session = Session {
        id: SessionId::new("s1"),
        name: "api".to_string(),
        terminals,
        role: Role::Owner,
        shared: false,
        structure: Structure::default(),
    };
    w.on_sessions(vec![session]);
    w.open_terminal(local.as_str(), "s1", "parent").unwrap();
    let _ = w.take_effects();
    let pane = w.layout.focused().unwrap();
    (w, pane)
}

#[test]
fn single_helper_click_opens_readonly_log_directly() {
    let (mut w, pane) =
        workspace_with_helpers(vec![make_terminal("h1", "dev", Some("parent"), TerminalState::Running)]);
    let btn = w.shells_button(w.panes.get(&pane).unwrap()).expect("button shown");
    assert_eq!(btn, Button { running: 1, total: 1, pressed: false });

    w.shells_button_click(pane);
    let shown = w.shells_shown().expect("panel open");
    assert_eq!(shown.view, View::Log(TerminalId::new("h1")));
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::ReadShell { terminal, .. } if terminal.as_str() == "h1")));

    // Clicking again toggles it closed.
    w.shells_button_click(pane);
    assert!(w.shells_shown().is_none());
}

#[test]
fn multiple_helpers_open_list_and_pick_switches_to_log() {
    let (mut w, pane) = workspace_with_helpers(vec![
        make_terminal("h1", "build", Some("parent"), TerminalState::Exited { code: Some(0), ended_by: None }),
        make_terminal("h2", "server", Some("parent"), TerminalState::Running),
    ]);
    let btn = w.shells_button(w.panes.get(&pane).unwrap()).expect("button shown");
    assert_eq!(btn, Button { running: 1, total: 2, pressed: false });

    w.shells_button_click(pane);
    let shown = w.shells_shown().expect("list open");
    assert_eq!(shown.view, View::List);

    // Running shell is sorted first (index 0 -> h2).
    w.shells_click(Hit::Pick(0)).unwrap();
    let shown = w.shells_shown().expect("log open");
    assert_eq!(shown.view, View::Log(TerminalId::new("h2")));

    // Back returns to list.
    w.shells_click(Hit::Back).unwrap();
    assert_eq!(w.shells_shown().unwrap().view, View::List);
}

#[test]
fn on_shell_read_populates_cache_and_notifies_when_viewed() {
    let (mut w, pane) =
        workspace_with_helpers(vec![make_terminal("h1", "server", Some("parent"), TerminalState::Running)]);
    let local = w.machines.local_id().clone();
    w.shells_button_click(pane);
    let _ = w.take_effects();

    let screen = ScreenText {
        history: vec!["booting".into()],
        lines: vec!["listening on :3000".into(), "".into()],
        cursor: (0, 1),
        cols: 80,
        rows: 2,
        title: None,
        folder: None,
        alternate: false,
        agent: None,
    };
    assert!(w.on_shell_read(&local, &TerminalId::new("h1"), Ok(screen)));
    let log = w.shell_log(&local, &TerminalId::new("h1")).expect("cached");
    assert_eq!(log.lines, vec!["booting", "listening on :3000"]);
}

#[test]
fn open_button_adds_tab_for_helper_and_reuses_it_when_already_open() {
    let (mut w, parent_pane) =
        workspace_with_helpers(vec![make_terminal("h1", "dev-server", Some("parent"), TerminalState::Running)]);
    w.shells_button_click(parent_pane);
    let _ = w.take_effects();

    w.shells_click(Hit::Open).expect("open helper in a tab");
    assert!(w.shells_shown().is_none(), "panel closes after opening");
    let helper_pane = w.layout.focused().expect("helper pane focused");
    assert_ne!(helper_pane, parent_pane);
    assert_eq!(w.panes[&helper_pane].terminal.as_ref().map(TerminalId::as_str), Some("h1"));
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Attach { terminal, .. } if terminal.as_str() == "h1")));
    let tab_count = w.layout.tabs().len();

    // Going back to parent and clicking Open again focuses the existing pane.
    w.focus(parent_pane);
    w.shells_button_click(parent_pane);
    let _ = w.take_effects();
    w.shells_click(Hit::Open).expect("focus existing helper pane");
    assert_eq!(w.layout.focused(), Some(helper_pane));
    assert_eq!(w.layout.tabs().len(), tab_count);
}

fn has_sidebar_row(w: &Workspace, id: &str) -> bool {
    let (rows, _) = crate::model::sidebar::rows(w);
    rows.iter().any(|r| matches!(&r.row, Row::Terminal { terminal, .. } if terminal.as_str() == id))
}

#[test]
fn a_helper_has_a_sidebar_row_only_while_a_pane_shows_it() {
    let (mut w, parent_pane) =
        workspace_with_helpers(vec![make_terminal("h1", "dev", Some("parent"), TerminalState::Running)]);
    assert!(has_sidebar_row(&w, "parent"));
    assert!(!has_sidebar_row(&w, "h1"), "never opened");

    w.shells_button_click(parent_pane);
    assert!(!has_sidebar_row(&w, "h1"), "reading its log doesn't open it");

    w.shells_click(Hit::Open).unwrap();
    let _ = w.take_effects();
    assert!(has_sidebar_row(&w, "h1"));

    w.run(Command::ClosePane, &[]).unwrap();
    let effects = w.take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::EndChecked { .. } | Effect::Remove { .. })),
        "closing a helper's pane leaves it running: {effects:?}"
    );
    assert!(!has_sidebar_row(&w, "h1"), "its pane closed and it tucked back into its parent");
}

#[test]
fn closing_a_helper_tab_tucks_it_back_into_its_parent_without_ending_it() {
    let (mut w, parent_pane) =
        workspace_with_helpers(vec![make_terminal("h1", "dev-server", Some("parent"), TerminalState::Running)]);
    w.shells_button_click(parent_pane);
    w.shells_click(Hit::Open).unwrap();
    let helper_pane = w.layout.focused().expect("helper pane focused");
    let helper_tab = w.layout.tab_of(helper_pane).expect("helper tab").id;
    let _ = w.take_effects();

    w.close_tab(helper_tab).unwrap();
    let effects = w.take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::EndChecked { .. } | Effect::Remove { .. })),
        "closing a helper's tab must not end or remove it: {effects:?}"
    );
    assert!(effects.iter().any(|e| matches!(e, Effect::Detach { pane } if *pane == helper_pane)));
    assert!(w.layout.tab(helper_tab).is_none(), "helper tab closed");
    assert_eq!(w.layout.focused(), Some(parent_pane), "focus returned to parent");
    assert!(!has_sidebar_row(&w, "h1"), "tucked back out of the sidebar");
    assert_eq!(
        w.shells_button(&w.panes[&parent_pane]),
        Some(Button { running: 1, total: 1, pressed: false }),
        "still listed under its parent's shells button"
    );

    // Promoting it again opens a fresh tab for the same running helper.
    w.shells_button_click(parent_pane);
    w.shells_click(Hit::Open).unwrap();
    let reopened = w.layout.focused().expect("reopened helper pane");
    assert_eq!(w.panes[&reopened].terminal.as_ref().map(TerminalId::as_str), Some("h1"));
}

#[test]
fn closing_an_exited_helper_tab_tucks_it_back_without_removing_it() {
    let (mut w, parent_pane) = workspace_with_helpers(vec![make_terminal(
        "h1",
        "build",
        Some("parent"),
        TerminalState::Exited { code: Some(0), ended_by: None },
    )]);
    w.shells_button_click(parent_pane);
    w.shells_click(Hit::Open).unwrap();
    let helper_pane = w.layout.focused().expect("helper pane focused");
    let helper_tab = w.layout.tab_of(helper_pane).expect("helper tab").id;
    let _ = w.take_effects();

    w.close_tab(helper_tab).unwrap();
    let effects = w.take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::EndChecked { .. } | Effect::Remove { .. })),
        "exited helper stays listed under its parent: {effects:?}"
    );
    assert_eq!(w.shells_button(&w.panes[&parent_pane]), Some(Button { running: 0, total: 1, pressed: false }));
}

#[test]
fn closing_an_orphaned_helper_tab_still_ends_it() {
    let (mut w, _) =
        workspace_with_helpers(vec![make_terminal("orphan", "dev", Some("removed"), TerminalState::Running)]);
    let local = w.machines.local_id().clone();
    w.open_terminal(local.as_str(), "s1", "orphan").unwrap();
    let orphan_pane = w.layout.focused().expect("orphan pane focused");
    let orphan_tab = w.layout.tab_of(orphan_pane).expect("orphan tab").id;
    let _ = w.take_effects();

    w.close_tab(orphan_tab).unwrap();
    let effects = w.take_effects();
    assert!(
        effects.iter().any(|e| matches!(e, Effect::EndChecked { terminal, .. } if terminal.as_str() == "orphan")),
        "an orphaned helper with no reachable parent ends when its tab closes: {effects:?}"
    );
}

#[test]
fn end_terminal_command_still_ends_a_promoted_helper() {
    let (mut w, parent_pane) =
        workspace_with_helpers(vec![make_terminal("h1", "dev", Some("parent"), TerminalState::Running)]);
    w.shells_button_click(parent_pane);
    w.shells_click(Hit::Open).unwrap();
    let _ = w.take_effects();

    w.run(Command::EndTerminal, &[]).unwrap();
    w.answer(true);
    let effects = w.take_effects();
    assert!(
        effects.iter().any(|e| matches!(e, Effect::EndChecked { terminal, .. } if terminal.as_str() == "h1")),
        "explicit End terminal still ends a helper: {effects:?}"
    );
}

#[test]
fn a_helper_whose_parent_cannot_be_opened_keeps_its_sidebar_row() {
    let (w, _) = workspace_with_helpers(vec![make_terminal("orphan", "dev", Some("removed"), TerminalState::Running)]);
    assert!(has_sidebar_row(&w, "orphan"));

    let (w, _) = workspace_with_helpers(vec![
        make_terminal("lost", "old", None, TerminalState::Lost),
        make_terminal("outlived", "dev", Some("lost"), TerminalState::Running),
    ]);
    assert!(has_sidebar_row(&w, "outlived"));
}
