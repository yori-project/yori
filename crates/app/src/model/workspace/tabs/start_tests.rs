//! Starting terminals and reconciling their session listings.

use super::super::tests::{connected, listed_again, started, structured, terminal, with_machines};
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
