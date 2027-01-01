use super::*;
use crate::model::commands::Command;
use crate::model::keymap::{Keymap, Platform};
use crate::model::sidebar::Row;
use crate::model::workspace::EndOutcome;
use crate::model::workspace::end_question::onlooker::{Onlooker, Who};
use yori_client::{Member, MemberId, Role, Session, SessionId, Size, Structure, Terminal, TerminalState};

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
        mic_ready: false,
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
    let pane = w.layout.stored_focus().unwrap();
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
    let helper_pane = w.layout.stored_focus().expect("helper pane focused");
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
    assert_eq!(w.layout.stored_focus(), Some(helper_pane));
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
    let helper_pane = w.layout.stored_focus().expect("helper pane focused");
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
    assert_eq!(w.layout.stored_focus(), Some(parent_pane), "focus returned to parent");
    assert!(!has_sidebar_row(&w, "h1"), "tucked back out of the sidebar");
    assert_eq!(
        w.shells_button(&w.panes[&parent_pane]),
        Some(Button { running: 1, total: 1, pressed: false }),
        "still listed under its parent's shells button"
    );

    // Promoting it again opens a fresh tab for the same running helper.
    w.shells_button_click(parent_pane);
    w.shells_click(Hit::Open).unwrap();
    let reopened = w.layout.stored_focus().expect("reopened helper pane");
    assert_eq!(w.panes[&reopened].terminal.as_ref().map(TerminalId::as_str), Some("h1"));
}

#[test]
fn closing_an_exited_helper_tab_removes_it() {
    let (mut w, parent_pane) = workspace_with_helpers(vec![make_terminal(
        "h1",
        "build",
        Some("parent"),
        TerminalState::Exited { code: Some(0), ended_by: None },
    )]);
    w.shells_button_click(parent_pane);
    w.shells_click(Hit::Open).unwrap();
    let helper_pane = w.layout.stored_focus().expect("helper pane focused");
    let helper_tab = w.layout.tab_of(helper_pane).expect("helper tab").id;
    let _ = w.take_effects();

    w.close_tab(helper_tab).unwrap();
    let effects = w.take_effects();
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Remove { terminal, .. } if terminal.as_str() == "h1")),
        "closing an exited helper's tab removes it: {effects:?}"
    );
    assert!(w.layout.tab(helper_tab).is_none(), "helper tab closed");
    assert_eq!(w.layout.stored_focus(), Some(parent_pane), "focus returned to parent");
}

#[test]
fn closing_an_orphaned_helper_tab_still_ends_it() {
    let (mut w, _) =
        workspace_with_helpers(vec![make_terminal("orphan", "dev", Some("removed"), TerminalState::Running)]);
    let local = w.machines.local_id().clone();
    w.open_terminal(local.as_str(), "s1", "orphan").unwrap();
    let orphan_pane = w.layout.stored_focus().expect("orphan pane focused");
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

fn watcher(name: &str) -> Member {
    Member {
        id: MemberId::for_tests(2),
        name: name.into(),
        fingerprint: yori_client::Fingerprint::parse("0000000000000002"),
        role: Role::Editor,
        is_you: false,
        counted_as: None,
        this_connection: false,
    }
}

#[test]
fn shells_panel_ends_running_helper_and_asks_when_watched() {
    let (mut w, parent_pane) =
        workspace_with_helpers(vec![make_terminal("h1", "dev-server", Some("parent"), TerminalState::Running)]);
    w.shells_button_click(parent_pane);
    let _ = w.take_effects();

    // Unwatched running helper ends immediately from the log header.
    w.shells_click(Hit::EndViewed).unwrap();
    let effects = w.take_effects();
    let ending = effects
        .iter()
        .find_map(|e| match e {
            Effect::EndChecked { ending, terminal, others, .. } if terminal.as_str() == "h1" => {
                assert!(others.is_empty());
                Some(*ending)
            }
            _ => None,
        })
        .expect("EndChecked emitted");

    // A refusal naming onlookers raises a confirmation prompt, and confirming retries naming them.
    let kai = Onlooker { name: "kai".into(), who: Who::Person, id: None };
    w.on_end_checked(ending, EndOutcome::Watched(vec![kai.clone()]));
    assert!(
        w.win()
            .prompt
            .as_ref()
            .is_some_and(|p| p.text.in_english().contains("kai") && p.text.in_english().contains("dev-server"))
    );
    w.answer(true);
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::EndChecked { terminal, others, .. } if terminal.as_str() == "h1" && others == std::slice::from_ref(&kai)
    )));

    // Ending a watched helper from the list asks before sending EndChecked.
    let mut watched = make_terminal("h2", "worker", Some("parent"), TerminalState::Running);
    watched.watchers = vec![watcher("kai")];
    let (mut w, parent_pane) = workspace_with_helpers(vec![
        watched,
        make_terminal("h3", "build", Some("parent"), TerminalState::Exited { code: Some(0), ended_by: None }),
    ]);
    w.shells_button_click(parent_pane);
    let _ = w.take_effects();
    w.shells_click(Hit::EndRow(0)).unwrap();
    assert!(w.take_effects().is_empty(), "watched helper waits for confirmation");
    assert!(
        w.win()
            .prompt
            .as_ref()
            .is_some_and(|p| p.text.in_english().contains("kai") && p.text.in_english().contains("worker"))
    );
    w.answer(true);
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::EndChecked { terminal, others, .. } if terminal.as_str() == "h2" && !others.is_empty()
    )));
}

#[test]
fn shells_panel_removes_exited_helpers_and_clears_all_exited() {
    let (mut w, parent_pane) = workspace_with_helpers(vec![
        make_terminal("h1", "server", Some("parent"), TerminalState::Running),
        make_terminal("h2", "build", Some("parent"), TerminalState::Exited { code: Some(0), ended_by: None }),
        make_terminal("h3", "lint", Some("parent"), TerminalState::Exited { code: Some(1), ended_by: None }),
    ]);
    w.shells_button_click(parent_pane);
    let _ = w.take_effects();

    // Viewing an exited helper and clicking Remove removes it and returns to the list.
    w.shells_click(Hit::Pick(1)).unwrap();
    assert_eq!(w.shells_shown().unwrap().view, View::Log(TerminalId::new("h2")));
    let _ = w.take_effects();
    w.shells_click(Hit::RemoveViewed).unwrap();
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Remove { terminal, .. } if terminal.as_str() == "h2")));
    assert_eq!(w.shells_shown().unwrap().view, View::List);

    // Clear exited removes every exited helper and leaves running ones untouched.
    w.shells_click(Hit::ClearExited).unwrap();
    let removed: Vec<String> = w
        .take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Remove { terminal, .. } => Some(terminal.as_str().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(removed, vec!["h2", "h3"]);
    assert!(w.shells_shown().is_some(), "running helper keeps the panel open");

    // Clearing when only exited helpers exist closes the panel.
    let (mut w, parent_pane) = workspace_with_helpers(vec![
        make_terminal("e1", "test", Some("parent"), TerminalState::Exited { code: Some(0), ended_by: None }),
        make_terminal("e2", "fmt", Some("parent"), TerminalState::Exited { code: Some(0), ended_by: None }),
    ]);
    w.shells_button_click(parent_pane);
    let _ = w.take_effects();
    w.shells_click(Hit::ClearExited).unwrap();
    let removed: Vec<String> = w
        .take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Remove { terminal, .. } => Some(terminal.as_str().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(removed, vec!["e1", "e2"]);
    assert!(w.shells_shown().is_none(), "panel closes once every shell is cleared");
}
