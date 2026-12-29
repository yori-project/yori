//! Starting a new session, including a fork from a focused terminal.

use super::super::tests::{connected, connected_one, listed_again, started, structured, terminal, with_machines};
use super::*;
use crate::language::InEnglish;
use crate::model::commands::Command;
use crate::model::machines::Reach;
use crate::model::pane::Status;
use bytes::Bytes;
use std::collections::BTreeSet;
use yori_client::Event;

#[test]
fn a_new_sessions_group_is_drawn_once_when_a_tab_joins_it_before_its_start_is_heard() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    let machine = w.machines.local_id().clone();
    let first = w.new_session_in(machine.clone(), None, Run::Shell).unwrap();
    w.take_effects();
    let id = format!("term{}", first.0);
    // Its machine lists it before saying it started, and a tab is opened in it from that listing.
    let mut sessions = listed_again(w.local_sessions());
    sessions.push(terminal(&id, TerminalState::Running));
    w.on_sessions(sessions);
    w.new_tab_in(Place::new(machine, SessionId::new(&id)), None, Run::Shell).unwrap();
    w.on_started(first, Ok(Started { session: SessionId::new(&id), terminal: TerminalId::new(&id) }));
    let tabs: Vec<TabId> = w.groups().into_iter().flat_map(|g| g.tabs).collect();
    let distinct: BTreeSet<&TabId> = tabs.iter().collect();
    assert_eq!(distinct.len(), tabs.len(), "each tab drawn once: {tabs:?}");
    assert_eq!(tabs.len(), 3, "the first session's tab and the new session's two: {tabs:?}");
}

#[test]
fn fork_menu_keeps_the_clicked_remote_terminal_across_focus_and_listing_changes() {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(Default::default()));
    w.on_machine_connected(&build);
    let mut session = structured("work", &["left", "right"], &[]);
    session.shared = false;
    w.on_machine_sessions(&build, vec![session.clone()]);
    w.run(Command::OpenSession, &["work".into()]).unwrap();
    let source = w.layout.active().unwrap().root.panes()[1];
    w.layout.focus(source);
    w.on_pane_event(source, Event::Redraw(Bytes::new()));
    w.keep_terminals = false;
    w.take_effects();
    let before = w.layout.tabs().len();
    w.open_pane_menu(source, (10.0, 10.0), None);
    let row = w.pane_menu_items().iter().position(|i| i.name.in_english() == "Fork conversation").unwrap();
    let other = w.layout.active().unwrap().root.panes()[0];
    w.layout.focus(other);
    w.on_pane_event(other, Event::Redraw(Bytes::new()));
    session.terminals.reverse();
    w.on_machine_sessions(&build, vec![session]);
    assert_eq!(w.layout.stored_focus(), Some(other));
    w.take_effects();
    assert_eq!(w.pane_menu_pick(Some(row)), None, "no command left for the window to run on focus");
    assert!(w.win().pane_menu.is_none());
    let pane = w.layout.stored_focus().unwrap();
    assert_ne!(pane, source);
    assert_eq!(w.layout.tabs().len(), before + 1);
    assert_eq!(w.panes[&pane].terminal, None);
    assert_eq!(w.panes[&pane].session, None);
    let size = w.panes[&pane].cells;
    assert_ne!(size, w.panes[&source].cells);
    assert_eq!(
        w.take_effects(),
        [Effect::ForkConversation(crate::model::workspace::tabs::ForkRequest {
            machine: build.clone(),
            pane,
            terminal: TerminalId::new("right"),
            size,
            keep: false
        })]
    );

    let session = SessionId::new("private");
    let terminal = TerminalId::new("child");
    w.on_started(pane, Ok(Started { session: session.clone(), terminal: terminal.clone() }));
    assert_eq!(w.take_effects(), [Effect::Attach { machine: build, pane, terminal, session: Some(session), size }]);
    assert_eq!(w.panes[&source].terminal, Some(TerminalId::new("right")));
    assert_eq!(w.panes[&source].status, Status::Live);
}

#[test]
fn fork_command_uses_focus_at_invocation_even_with_a_menu_on_another_pane() {
    let (mut w, source) = connected_one();
    w.run(Command::SplitRight, &[]).unwrap();
    let other = started(&mut w);
    w.layout.focus(source);
    w.open_pane_menu(source, (10.0, 10.0), None);
    w.layout.focus(other);
    assert!(!Command::ForkConversation.repeats());
    w.run(Command::ForkConversation, &[]).unwrap();
    assert!(matches!(
        w.take_effects().as_slice(),
        [Effect::ForkConversation(fork)] if Some(&fork.terminal) == w.panes[&other].terminal.as_ref()
    ));
    assert_eq!(w.panes[&source].status, Status::Live);
}

#[test]
fn fork_menu_never_substitutes_a_new_terminal_in_the_same_pane() {
    let (mut w, source) = connected_one();
    w.open_pane_menu(source, (10.0, 10.0), None);
    let row = w.pane_menu_items().iter().position(|i| i.name.in_english() == "Fork conversation").unwrap();
    let mut sessions = listed_again(w.local_sessions());
    let replacement = TerminalId::new("replacement");
    sessions[0].terminals[0].id = replacement.clone();
    let yori_client::Node::Pane { terminal, .. } = &mut sessions[0].structure.tabs[0].root else { panic!() };
    *terminal = replacement.clone();
    w.on_sessions(sessions);
    let current = w.keyboard_pane().unwrap();
    assert_ne!(source, current);
    w.on_pane_event(current, Event::Redraw(Bytes::new()));
    assert_eq!(w.panes[&current].terminal, Some(replacement));
    assert_eq!(w.panes[&current].status, Status::Live);
    w.take_effects();
    assert!(w.pane_menu_items()[row].dimmed);
    assert_eq!(w.pane_menu_pick(Some(row)), None);
    assert_eq!(w.take_effects(), []);
}

#[test]
fn fork_menu_never_uses_the_remaining_pane_when_the_clicked_one_closes() {
    let (mut w, other) = connected_one();
    w.ends_terminals = true;
    w.run(Command::SplitRight, &[]).unwrap();
    let source = started(&mut w);
    w.open_pane_menu(source, (10.0, 10.0), None);
    let row = w.pane_menu_items().iter().position(|i| i.name.in_english() == "Fork conversation").unwrap();
    w.close_pane(source).unwrap();
    w.take_effects();
    assert_eq!(w.layout.stored_focus(), Some(other));
    assert!(!w.panes.contains_key(&source));
    assert_eq!(w.pane_menu_pick(Some(row)), None);
    assert_eq!(w.take_effects(), []);
}

#[test]
fn fork_menu_rejects_an_ended_listing_even_before_the_attachment_reports_it() {
    let (mut w, source) = connected_one();
    w.open_pane_menu(source, (10.0, 10.0), None);
    let row = w.pane_menu_items().iter().position(|i| i.name.in_english() == "Fork conversation").unwrap();
    let mut sessions = listed_again(w.local_sessions());
    sessions[0].terminals[0].state = TerminalState::Exited { code: Some(0), ended_by: None };
    w.on_sessions(sessions);
    assert_eq!(w.panes[&source].status, Status::Live);
    assert!(w.pane_menu_items()[row].dimmed);
    assert_eq!(w.pane_menu_pick(Some(row)), None);
    assert_eq!(w.take_effects(), []);
}

#[test]
fn fork_menu_never_adopts_an_id_that_arrived_after_it_opened() {
    let (mut w, source) = connected_one();
    let terminal = w.panes.get_mut(&source).unwrap().terminal.take();
    w.open_pane_menu(source, (10.0, 10.0), None);
    let row = w.pane_menu_items().iter().position(|i| i.name.in_english() == "Fork conversation").unwrap();
    w.panes.get_mut(&source).unwrap().terminal = terminal;
    assert_eq!(w.pane_menu_pick(Some(row)), None);
    assert_eq!(w.take_effects(), []);
}

#[test]
fn fork_menu_rejects_a_machine_change_even_with_the_same_terminal_id() {
    let (mut w, source) = connected_one();
    w.open_pane_menu(source, (10.0, 10.0), None);
    let row = w.pane_menu_items().iter().position(|i| i.name.in_english() == "Fork conversation").unwrap();
    w.on_this_machine(MachineId::new("another"), "another".into());
    assert_eq!(w.pane_menu_pick(Some(row)), None);
    assert_eq!(w.take_effects(), []);
}

#[test]
fn unknown_fork_warns_without_retrying_attaching_a_guess_or_closing_the_source() {
    let (mut w, source) = connected_one();
    w.run(Command::ForkConversation, &[]).unwrap();
    let pending = w.layout.stored_focus().unwrap();
    assert!(matches!(w.take_effects().as_slice(), [Effect::ForkConversation(_)]));
    w.on_fork_unknown(pending);
    let warning = w.footer().unwrap();
    let text = warning.in_english();
    assert!(text.contains("outcome unknown"));
    assert!(text.contains("may already exist"));
    assert!(text.contains("Check this machine's sessions before retrying"));
    assert!(!text.contains("couldn't") && !text.contains("refused"));
    assert_eq!(w.panes[&pending].status.as_str(), "fork outcome unknown");
    w.panes.get_mut(&pending).unwrap().machine_note = Some(Said::AsSent("machine offline".into()));
    assert_eq!(w.panes[&pending].note(), Some(warning));
    let mut sessions = listed_again(w.local_sessions());
    sessions.push(terminal("possible-child", TerminalState::Running));
    w.on_sessions(sessions);
    assert_eq!(w.panes[&pending].terminal, None);
    assert_eq!(w.panes[&source].status, Status::Live);
    assert_eq!(w.take_effects(), []);
    w.close_pane(pending).unwrap();
    assert_eq!(w.layout.stored_focus(), Some(source));
    assert_eq!(w.take_effects(), []);
}

#[test]
fn closing_a_fork_before_its_answer_still_warns_about_a_possible_child() {
    let (mut w, source) = connected_one();
    w.run(Command::ForkConversation, &[]).unwrap();
    let pending = w.layout.stored_focus().unwrap();
    w.take_effects();
    w.close_pane(pending).unwrap();
    w.on_fork_unknown(pending);
    assert!(w.footer().in_english().unwrap().contains("outcome unknown"));
    assert_eq!(w.layout.stored_focus(), Some(source));
    assert_eq!(w.panes[&source].status, Status::Live);
    assert_eq!(w.take_effects(), []);
}

#[test]
fn a_refused_fork_closes_only_its_provisional_tab_and_says_why_without_retrying() {
    let (mut w, source) = connected_one();
    w.run(Command::ForkConversation, &[]).unwrap();
    let pending = w.layout.stored_focus().unwrap();
    assert!(matches!(w.take_effects().as_slice(), [Effect::ForkConversation(fork)] if fork.keep));
    w.on_fork_refused(pending, Said::AsSent("update this machine".into()));
    assert_eq!(w.layout.stored_focus(), Some(source));
    assert_eq!(w.layout.tabs().len(), 1);
    assert!(!w.panes.contains_key(&pending));
    assert_eq!(w.panes[&source].status, Status::Live);
    assert!(w.footer().in_english().unwrap().contains("update this machine"));
    assert_eq!(w.take_effects(), []);
}

#[test]
fn fork_conversation_never_uses_an_argument_a_missing_id_or_a_dead_terminal() {
    let (mut w, source) = connected_one();
    assert!(w.run(Command::ForkConversation, &["another".into()]).is_err());
    let id = w.panes.get_mut(&source).unwrap().terminal.take();
    assert!(w.run(Command::ForkConversation, &[]).is_err());
    w.panes.get_mut(&source).unwrap().terminal = id;
    w.on_pane_event(source, Event::Exited(Some(0)));
    w.take_effects();
    w.open_pane_menu(source, (10.0, 10.0), None);
    let row = w.pane_menu_items().iter().position(|i| i.name.in_english() == "Fork conversation").unwrap();
    assert_eq!(w.pane_menu_pick(Some(row)), None);
    assert!(w.run(Command::ForkConversation, &[]).is_err());
    assert_eq!(w.layout.tabs().len(), 1);
    assert_eq!(w.take_effects(), []);
}

#[test]
fn fork_refusal_is_visible_after_its_provisional_window_closes() {
    let (mut workspace, source) = connected_one();
    workspace.run(Command::ForkConversation, &[]).unwrap();
    let pending = workspace.layout.stored_focus().unwrap();
    let provisional_window = workspace.tab_to_new_window(None).unwrap();
    workspace.take_effects();
    workspace.on_fork_refused(pending, Said::AsSent("no exact saved chat ID".into()));
    assert!(workspace.view_of(provisional_window).is_none());
    assert_eq!(workspace.layout.stored_focus(), Some(source));
    assert_eq!(workspace.panes[&source].status, Status::Live);
    assert!(workspace.footer().in_english().is_some_and(|text| text.contains("no exact saved chat ID")));
    assert!(!workspace.panes.contains_key(&pending));
}

#[test]
fn closing_a_pending_fork_does_not_let_its_late_refusal_close_the_next_one() {
    let (mut w, source) = connected_one();
    w.run(Command::ForkConversation, &[]).unwrap();
    let first = w.layout.stored_focus().unwrap();
    w.close_pane(first).unwrap();
    w.run(Command::ForkConversation, &[]).unwrap();
    let second = w.layout.stored_focus().unwrap();
    assert_ne!(first, second);
    w.on_fork_refused(first, Said::AsSent("the first request failed".into()));
    assert_eq!(w.layout.stored_focus(), Some(second));
    assert_eq!(w.footer(), None);
    assert_eq!(w.panes[&source].status, Status::Live);
    assert!(matches!(w.take_effects().as_slice(), [Effect::ForkConversation(_), Effect::ForkConversation(_)]));
}

#[test]
fn a_confirmed_fork_attaches_by_exact_ids_before_its_listing_arrives() {
    let (mut workspace, source) = connected_one();
    workspace.run(Command::ForkConversation, &[]).unwrap();
    let pending = workspace.layout.stored_focus().unwrap();
    workspace.take_effects();
    let session = SessionId::new("fork-session");
    let terminal = TerminalId::new("fork-terminal");
    workspace.on_started(pending, Ok(Started { session: session.clone(), terminal: terminal.clone() }));
    assert_eq!(workspace.panes[&pending].terminal.as_ref(), Some(&terminal));
    assert_eq!(workspace.panes[&pending].session.as_ref(), Some(&session));
    assert_eq!(workspace.panes[&source].status, Status::Live);
    assert!(workspace.take_effects().iter().any(|effect| matches!(
        effect, Effect::Attach { pane, terminal: actual, session: Some(actual_session), .. }
        if *pane == pending && actual == &terminal && actual_session == &session
    )));
    let tab = workspace.layout.tab_of(pending).unwrap().id;
    workspace.rebuild();
    assert_eq!(workspace.layout.stored_focus(), Some(pending));
    let older = listed_again(workspace.local_sessions());
    workspace.on_sessions(older);
    assert_eq!(workspace.layout.tab_of(pending).unwrap().id, tab);
    assert_eq!(workspace.panes[&pending].terminal.as_ref(), Some(&terminal));
    assert!(
        !workspace
            .take_effects()
            .iter()
            .any(|effect| matches!(effect, Effect::Detach { .. } | Effect::Leave { .. } | Effect::ForkConversation(_)))
    );
    list_confirmed_fork(&mut workspace, &session, &terminal);
    assert_eq!(workspace.layout.stored_focus(), Some(pending));
    assert_eq!(workspace.layout.tab_of(pending).unwrap().id, tab);
    assert_eq!(workspace.panes[&pending].terminal.as_ref(), Some(&terminal));
    assert!(!workspace.take_effects().iter().any(|effect| matches!(
        effect,
        Effect::Attach { .. } | Effect::Detach { .. } | Effect::Leave { .. } | Effect::ForkConversation(_)
    )));
}

#[test]
fn closing_a_confirmed_fork_before_listing_keeps_it_closed() {
    let (mut workspace, source) = connected_one();
    workspace.run(Command::ForkConversation, &[]).unwrap();
    let pending = workspace.layout.stored_focus().unwrap();
    let session = SessionId::new("fork-session");
    let terminal = TerminalId::new("fork-terminal");
    workspace.on_started(pending, Ok(Started { session: session.clone(), terminal: terminal.clone() }));
    workspace.take_effects();
    workspace.close_pane(pending).unwrap();
    let effects = workspace.take_effects();
    let ending = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::EndChecked { ending, terminal: target, .. } if target == &terminal => Some(*ending),
            _ => None,
        })
        .expect("normal close checks the exact confirmed terminal");
    workspace.rebuild();
    let older = listed_again(workspace.local_sessions());
    workspace.on_sessions(older);
    list_confirmed_fork(&mut workspace, &session, &terminal);
    assert_eq!(workspace.layout.stored_focus(), Some(source));
    assert_eq!(workspace.layout.tabs().len(), 1);
    assert!(workspace.strip.endings.hides(pending));
    assert!(
        !workspace
            .take_effects()
            .iter()
            .any(|effect| matches!(effect, Effect::Attach { .. } | Effect::ForkConversation(_)))
    );
    workspace.on_end_checked(ending, EndOutcome::Ended);
    workspace.rebuild();
    assert!(!workspace.panes.contains_key(&pending));
    assert_eq!(workspace.layout.stored_focus(), Some(source));
    assert_eq!(workspace.layout.tabs().len(), 1);
}

fn list_confirmed_fork(workspace: &mut Workspace, session: &SessionId, child: &TerminalId) {
    let mut listing = listed_again(workspace.local_sessions());
    let mut fork = terminal(child.as_str(), TerminalState::Running);
    fork.id = session.clone();
    fork.terminals[0].session = session.clone();
    fork.shared = false;
    listing.push(fork);
    workspace.on_sessions(listing);
}

#[test]
fn closing_a_pending_fork_does_not_retarget_its_late_confirmation() {
    let (mut workspace, source) = connected_one();
    workspace.run(Command::ForkConversation, &[]).unwrap();
    let first = workspace.layout.stored_focus().unwrap();
    workspace.close_pane(first).unwrap();
    workspace.run(Command::ForkConversation, &[]).unwrap();
    let second = workspace.layout.stored_focus().unwrap();
    workspace.take_effects();
    workspace.on_started(first, Ok(Started { session: SessionId::new("late"), terminal: TerminalId::new("late") }));
    assert_eq!(workspace.layout.stored_focus(), Some(second));
    assert_eq!(workspace.panes[&second].terminal, None);
    assert_eq!(workspace.panes[&source].status, Status::Live);
    assert_eq!(workspace.take_effects(), []);
}

#[test]
fn regression_shared_replacement_keeps_queued_input_and_detach_on_the_old_terminal() {
    let mut session = structured("work", &["a", "b"], &[&["a"], &["b"]]);
    let mut w = connected(None, vec![session.clone()]);
    let [a, b] = w.layout.all_panes()[..] else { panic!() };
    w.take_effects();
    w.on_pane_event(a, Event::Redraw(Bytes::new()));
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    w.focus(a);
    assert!(w.keys_to(a, b"x".to_vec()));
    let yori_client::Node::Pane { terminal, .. } = &mut session.structure.tabs[0].root else { panic!() };
    *terminal = TerminalId::new("b");
    w.on_sessions(vec![session]);
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Detach { pane: a }), "{effects:?}");
    assert_eq!(super::super::tests::inputs(&effects, a), [b"x".to_vec()]);
    assert!(!w.strip.pane_keys.contains_key(&a));
    assert!(w.panes.are_one(w.layout.all_panes()[0], b));
    w.on_attach_failed(a, "late".into());
    assert_eq!(w.panes[&b].status, Status::Attaching);
}

#[test]
fn regression_start_adopts_the_screen_already_opened_from_the_listing() {
    let mut w = connected(None, vec![structured("work", &["a"], &[&["a"]])]);
    let machine = w.machines.local_id().clone();
    let first = w.new_session_in(machine.clone(), None, Run::Shell).unwrap();
    w.take_effects();
    let mut sessions = listed_again(w.local_sessions());
    sessions.push(terminal("new", TerminalState::Running));
    w.on_sessions(sessions);
    super::super::layouts::tests::show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"},{"type":"terminal","id":"pin","shows":"chosen"}]}}"#,
    );
    let session = SessionId::new("new");
    let terminal = TerminalId::new("new");
    w.choose(&"pin".into(), (Place::new(machine, session.clone()), terminal.clone())).unwrap();
    let block = w.keyboard_pane().unwrap();
    w.on_pane_event(block, Event::Redraw(Bytes::from_static(b"hello")));
    w.on_started(first, Ok(Started { session, terminal }));
    assert!(w.panes.are_one(first, block));
    assert_eq!(w.panes[&first].status, Status::Live);
    assert_eq!(w.take_effects().iter().filter(|e| matches!(e, Effect::Attach { .. })).count(), 1);
}

#[test]
fn regression_new_tab_uses_the_chosen_blocks_machine_session_and_folder() {
    let (mut w, build, _) = with_machines();
    w.run(Command::NewSession, &[]).unwrap();
    started(&mut w);
    w.on_machine_reach(&build, Reach::online(Default::default()));
    w.on_machine_connected(&build);
    let mut remote = structured("work", &["b", "c"], &[&["c"]]);
    remote.terminals[0].folder = Some("/project".into());
    w.on_machine_sessions(&build, vec![remote]);
    super::super::layouts::tests::show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"},{"type":"terminal","id":"pin","shows":"chosen"}]}}"#,
    );
    let session = SessionId::new("work");
    w.choose(&"pin".into(), (Place::new(build.clone(), session.clone()), TerminalId::new("b"))).unwrap();
    super::super::agents::tests::with_stand_in(&mut w);
    let mut installed = crate::model::catalog::Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    installed.paths.insert("yori-fake-agent".into(), "/bin/yori-fake-agent".into());
    w.on_looked(&build, Ok(installed));
    w.take_effects();
    for command in [Command::NewTab, Command::StartAgent] {
        let block = w.panes_in_blocks(w.win())[0].1;
        w.focus(block);
        let args = if command == Command::StartAgent { vec!["yori-fake-agent".into()] } else { vec![] };
        w.run(command, &args).in_english().unwrap();
        let effects = w.take_effects();
        let Some(Effect::Start { machine, what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. }))
        else {
            panic!("{effects:?}");
        };
        assert_eq!(machine, &build);
        assert_eq!(what.session.as_ref(), Some(&session));
        assert_eq!(what.folder, Some("/project".into()));
        assert_eq!(what.command.is_some(), !args.is_empty());
    }
}
