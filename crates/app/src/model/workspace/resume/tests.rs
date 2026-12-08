//! An agent started from the catalog with an id
//! where its machine keeps conversations, and the history tab's Resume:
//! offered while nothing there runs the conversation, dimmed while the
//! agent isn't installed, starting in the recorded folder in the session
//! while it runs and else in a new one, a refusal said in the tab.

use super::super::tests::{T, connected_with, started};
use super::super::{Effect, Workspace};
use crate::model::catalog::{Catalog, Installed, parse};
use crate::model::commands::Command;
use crate::model::history::{HistoryEffect, HistoryNotice};
use crate::model::layout::PaneId;
use crate::model::resume::Resume;
use std::path::PathBuf;
use yori_client::{
    Conversation, Feature, Happened, HistoryEntry, HistoryPage, StartTerminal, TerminalId, TerminalState,
};

const STAND_IN: &str = r##"[[program]]
id = "yori-fake-agent"
name = "yori-fake-agent"
kind = "agent"
match = ["yori-fake-agent"]
detect = "yori-fake-agent"
start = ["yori-fake-agent"]
conversation = ["--session-id", "{conversation}"]
resume = ["--resume", "{conversation}"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }
"##;

/// The login shell's start of the stand-in, as found installed.
const SHELL: [&str; 6] = ["/bin/sh", "-l", "-c", "exec \"$@\"", "sh", "/s/bin/yori-fake-agent"];

/// This machine, its daemon keeping conversations if `keeps`, with a
/// terminal open, the stand-in in the catalog and, if `installed`, found.
fn with_stand_in(keeps: bool, installed: bool) -> (T, PaneId) {
    let mut w = connected_with(None, vec![], move |f| {
        matches!(f, Feature::Keep | Feature::Sessions) || (keeps && f == Feature::Conversation)
    });
    let pane = started(&mut w);
    w.catalog = Catalog::of(parse(STAND_IN).unwrap()).0;
    let local = w.machines.local_id().clone();
    let mut found = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    if installed {
        found.paths.insert("yori-fake-agent".into(), "/s/bin/yori-fake-agent".into());
    }
    w.installs.reached(&local);
    w.installs.take_asks();
    w.on_looked(&local, Ok(found));
    w.take_effects();
    (w, pane)
}

/// The one start among `effects`.
fn start_in(effects: &[Effect]) -> &StartTerminal {
    let starts: Vec<&StartTerminal> = effects
        .iter()
        .filter_map(|e| match e {
            Effect::Start { what, .. } => Some(what),
            _ => None,
        })
        .collect();
    let [what] = starts.as_slice() else { panic!("{effects:?}") };
    what
}

#[test]
fn an_agent_gets_a_new_id_only_where_its_machine_keeps_conversations() {
    let (mut w, _) = with_stand_in(true, true);
    w.run(Command::StartAgent, &["yori-fake-agent".into()]).unwrap();
    let effects = w.take_effects();
    let what = start_in(&effects);
    let c = what.conversation.clone().expect("a conversation");
    assert_eq!((c.program.as_str(), c.id.len()), ("yori-fake-agent", 36));
    let argv: Vec<&str> = what.command.as_ref().unwrap().iter().map(String::as_str).collect();
    assert_eq!(argv, [&SHELL[..], &["--session-id", c.id.as_str()]].concat());
    // Each start its own.
    w.run(Command::StartAgent, &["yori-fake-agent".into()]).unwrap();
    assert_ne!(start_in(&w.take_effects()).conversation.as_ref().map(|c| c.id.clone()), Some(c.id));
    // A daemon from before: started as ever, with no id.
    let (mut w, _) = with_stand_in(false, true);
    w.run(Command::StartAgent, &["yori-fake-agent".into()]).unwrap();
    let effects = w.take_effects();
    let what = start_in(&effects);
    assert_eq!((what.command.clone(), what.conversation.clone()), (Some(SHELL.map(String::from).to_vec()), None));
}

/// The conversation `c-1` started in `/src/api/web`, by `terminal`.
fn resumable(number: u64, terminal: &str) -> HistoryEntry {
    HistoryEntry {
        number,
        at: 1_794_373_327_000,
        what: Happened::TerminalStarted {
            terminal: TerminalId::new(terminal),
            address: "api/2".into(),
            by: None,
            command: "yori-fake-agent".into(),
            conversation: Some(conversation()),
            folder: Some(PathBuf::from("/src/api/web")),
        },
    }
}

fn conversation() -> Conversation {
    Conversation { program: "yori-fake-agent".into(), id: "c-1".into() }
}

/// `pane`'s session's history tab, read: a start with conversation `c-1`
/// and a plain one.
fn history_of(w: &mut T, pane: PaneId) -> PaneId {
    w.layout.focus(pane);
    w.run(Command::SessionHistory, &[]).unwrap();
    let tab = w.layout.focused().unwrap();
    let ask = w.take_effects().into_iter().find_map(|e| match e {
        Effect::History(HistoryEffect::Read { ask, .. }) => Some(ask),
        _ => None,
    });
    let plain = HistoryEntry { number: 2, at: 1, what: Happened::SessionEnded };
    let page = HistoryPage { entries: vec![resumable(1, "#00000000000000aa"), plain], more: false };
    w.on_history(HistoryNotice::Read { pane: tab, ask: ask.expect("read on opening"), result: Ok(page) });
    w.take_effects();
    tab
}

/// Each entry's Resume, newest first.
fn offered(w: &Workspace, tab: PaneId) -> Vec<Option<Resume>> {
    w.history_lines(tab).into_iter().map(|l| l.resume).collect()
}

#[test]
fn resume_is_offered_while_nothing_runs_the_conversation_and_dimmed_while_the_agent_isnt_installed() {
    let (mut w, pane) = with_stand_in(true, true);
    let tab = history_of(&mut w, pane);
    let ready = Some(Resume::Ready { program: "yori-fake-agent".into() });
    assert_eq!(offered(&w, tab), [None, ready.clone()], "only the start with a conversation");
    // Listed running there (the daemon says so): no button.
    let mut sessions = w.local_sessions().to_vec();
    sessions[0].terminals[0].conversation = Some(conversation());
    w.on_sessions(sessions.clone());
    assert_eq!(offered(&w, tab), [None, None]);
    // Its program ended: listed with none, offered again.
    sessions[0].terminals[0].conversation = None;
    sessions[0].terminals[0].state = TerminalState::Exited { code: Some(0) };
    w.on_sessions(sessions);
    assert_eq!(offered(&w, tab), [None, ready]);
    // Not installed there: dimmed, saying so.
    let (mut w, pane) = with_stand_in(true, false);
    let tab = history_of(&mut w, pane);
    let Some(Resume::Dimmed { why, .. }) = offered(&w, tab).remove(1) else { panic!() };
    assert_eq!(why, "yori-fake-agent isn't installed on box");
    assert_eq!(w.history_resume(tab, 1), Err(why));
    assert!(w.take_effects().is_empty(), "nothing started");
}

#[test]
fn a_click_resumes_in_the_recorded_folder_in_its_session_while_it_runs_else_in_a_new_one() {
    let (mut w, pane) = with_stand_in(true, true);
    let tab = history_of(&mut w, pane);
    let session = w.panes[&pane].session.clone().unwrap();
    w.history_resume(tab, 1).unwrap();
    let effects = w.take_effects();
    let what = start_in(&effects);
    assert_eq!(what.session.as_ref(), Some(&session), "a new tab of the session that runs");
    assert_eq!(what.folder.as_deref(), Some(std::path::Path::new("/src/api/web")));
    assert_eq!(what.conversation, Some(conversation()));
    let argv: Vec<&str> = what.command.as_ref().unwrap().iter().map(String::as_str).collect();
    assert_eq!(argv, [&SHELL[..], &["--resume", "c-1"]].concat());
    let resumed = w.layout.focused().unwrap();
    assert!(resumed != tab && w.panes.contains_key(&resumed), "the new tab is focused");
    // It started; then its session went: a new session there, in the folder.
    let started = yori_client::Started { session, terminal: TerminalId::new("#00000000000000bb") };
    w.on_started(resumed, Ok(started));
    w.on_sessions(vec![]);
    w.history_resume(tab, 1).unwrap();
    let effects = w.take_effects();
    let what = start_in(&effects);
    assert_eq!((what.session.clone(), what.folder.clone()), (None, Some(PathBuf::from("/src/api/web"))));
}

#[test]
fn a_refused_resume_closes_its_tab_and_says_why_in_the_history_tab() {
    let (mut w, pane) = with_stand_in(true, true);
    let tab = history_of(&mut w, pane);
    w.history_resume(tab, 1).unwrap();
    let Some(Effect::Start { pane: new, .. }) =
        w.take_effects().into_iter().find(|e| matches!(e, Effect::Start { .. }))
    else {
        panic!()
    };
    let why = "that conversation is running in api/3";
    w.on_started(new, Err(why.into()));
    assert!(!w.panes.contains_key(&new), "its tab went");
    assert_eq!((w.layout.focused(), w.history[&tab].said()), (Some(tab), Some(why.to_string())));
    // The next resume clears it.
    w.history_resume(tab, 1).unwrap();
    assert_eq!(w.history[&tab].said(), None);
}

#[test]
fn while_a_resume_starts_its_tab_offers_none_and_a_second_click_sends_nothing() {
    let (mut w, pane) = with_stand_in(true, true);
    let tab = history_of(&mut w, pane);
    w.history_resume(tab, 1).unwrap();
    let Some(Effect::Start { pane: new, .. }) =
        w.take_effects().into_iter().find(|e| matches!(e, Effect::Start { .. }))
    else {
        panic!()
    };
    assert_eq!(offered(&w, tab)[1], Some(Resume::Starting { program: "yori-fake-agent".into() }));
    assert_eq!(w.history_resume(tab, 1), Err("a resume from this history is starting".into()));
    assert!(w.take_effects().is_empty(), "no second start");
    // Answered: offered again (until the listing says it runs).
    let session = w.panes[&pane].session.clone().unwrap();
    let started = yori_client::Started { session, terminal: TerminalId::new("#00000000000000bb") };
    w.on_started(new, Ok(started));
    assert_eq!(offered(&w, tab)[1], Some(Resume::Ready { program: "yori-fake-agent".into() }));
}

#[test]
fn a_refusal_is_said_until_the_tab_next_reads_its_entries() {
    let (mut w, pane) = with_stand_in(true, true);
    let tab = history_of(&mut w, pane);
    w.history_resume(tab, 1).unwrap();
    let Some(Effect::Start { pane: new, .. }) =
        w.take_effects().into_iter().find(|e| matches!(e, Effect::Start { .. }))
    else {
        panic!()
    };
    w.on_started(new, Err("that conversation is running in api/3".into()));
    assert!(w.history[&tab].said().is_some());
    let ask = w.history.get_mut(&tab).unwrap().read_newest(tab);
    let HistoryEffect::Read { ask, .. } = ask else { panic!() };
    let page = HistoryPage { entries: vec![resumable(1, "#00000000000000aa")], more: false };
    w.on_history(HistoryNotice::Read { pane: tab, ask, result: Ok(page) });
    assert_eq!(w.history[&tab].said(), None, "the read replaced it");
}
