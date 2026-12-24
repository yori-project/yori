//! A watcher's footer when its pane goes because someone else ended its
//! terminal: who did it as the daemon says, never this device, never for
//! this app's own close, and no layout offered back to the ended terminal.

use super::super::super::commands::Command;
use super::super::Effect;
use super::super::Workspace;
use super::super::end_question::tests::one_watched;
use super::super::tests::{T, connected, listed_again, started};
use crate::language::InEnglish as _;
use yori_client::{Person, Removal, Role, TerminalId, TerminalState};

fn person(name: &str, is_you: bool, is_this_device: bool) -> Person {
    Person { name: name.into(), fingerprint: None, is_you, is_this_device }
}

fn kai() -> Person {
    person("kai", false, false)
}

/// The machine lists `terminal` ended by `by`, its pane closed there.
fn ended_and_closed_there(w: &mut T, terminal: &TerminalId, by: Option<Person>) {
    let mut sessions = listed_again(w.local_sessions());
    for s in &mut sessions {
        s.structure.tabs.clear();
        for t in s.terminals.iter_mut().filter(|t| &t.id == terminal) {
            t.state = TerminalState::Exited { code: Some(0), ended_by: by.clone() };
        }
    }
    Workspace::on_sessions(w, sessions);
}

/// The session the first listed terminal is in, by name.
fn session(w: &T) -> String {
    w.local_sessions()[0].name.clone()
}

fn checks_ends(w: &mut T) {
    let local = w.machines.local_id().clone();
    w.on_checks_ends(&local, true);
}

#[test]
fn a_watchers_pane_that_goes_says_who_ended_its_terminal_and_is_never_offered_back() {
    let (mut w, a, t) = one_watched();
    checks_ends(&mut w);
    let api = session(&w);
    ended_and_closed_there(&mut w, &t, Some(kai()));
    assert!(w.layout.tab_of(a).is_none() && !w.panes.contains_key(&a), "its pane goes");
    assert_eq!(w.footer().in_english(), Some(format!("kai ended `sh` in {api}")));
    // This Owner's device gives no layout back to the ended terminal.
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Arrange { .. })), "{effects:?}");
    assert!(w.layout.tabs().is_empty());
}

#[test]
fn one_of_your_own_devices_is_named_as_yours_and_this_one_not_at_all() {
    let (mut w, _, t) = one_watched();
    checks_ends(&mut w);
    let api = session(&w);
    ended_and_closed_there(&mut w, &t, Some(person("laptop", true, false)));
    assert_eq!(w.footer().in_english(), Some(format!("your laptop ended `sh` in {api}")));

    let (mut w, _, t) = one_watched();
    checks_ends(&mut w);
    ended_and_closed_there(&mut w, &t, Some(person("desktop", true, true)));
    assert_eq!(w.footer(), None, "the person did it here");
}

#[test]
fn a_removal_told_before_the_list_without_it_says_who_had_ended_it() {
    let (mut w, a, t) = one_watched();
    checks_ends(&mut w);
    let api = session(&w);
    let local = w.machines.local_id().clone();
    let removal = Removal::Removed {
        session: w.local_sessions()[0].id.clone(),
        terminal: t.clone(),
        by: Some(kai()),
        ended_by: Some(kai()),
    };
    w.on_removed(&local, removal);
    // Its session's last terminal: the session goes from the list with it.
    Workspace::on_sessions(&mut w, Vec::new());
    assert!(!w.panes.contains_key(&a));
    assert_eq!(w.footer().in_english(), Some(format!("kai ended `sh` in {api}")));
}

#[test]
fn a_removal_told_with_a_list_still_listing_its_terminal_is_said_with_the_list_without_it() {
    let (mut w, a, t) = one_watched();
    checks_ends(&mut w);
    let api = session(&w);
    let local = w.machines.local_id().clone();
    let removal = Removal::Removed {
        session: w.local_sessions()[0].id.clone(),
        terminal: t.clone(),
        by: Some(kai()),
        ended_by: Some(kai()),
    };
    // The list task took its list before the removal came.
    w.on_removed(&local, removal);
    let again = listed_again(w.local_sessions());
    Workspace::on_sessions(&mut w, again);
    assert!(w.panes.contains_key(&a));
    Workspace::on_sessions(&mut w, Vec::new());
    assert!(!w.panes.contains_key(&a));
    assert_eq!(w.footer().in_english(), Some(format!("kai ended `sh` in {api}")));
}

#[test]
fn a_terminal_gone_untold_after_it_was_listed_ended_says_who_that_list_said() {
    let (mut w, a, t) = one_watched();
    checks_ends(&mut w);
    let api = session(&w);
    let mut sessions = listed_again(w.local_sessions());
    for x in sessions[0].terminals.iter_mut().filter(|x| x.id == t) {
        x.state = TerminalState::Exited { code: Some(0), ended_by: Some(kai()) };
    }
    Workspace::on_sessions(&mut w, sessions);
    assert!(w.panes.contains_key(&a), "its pane shows it ended");
    // Its removal never told (the list read afresh).
    Workspace::on_sessions(&mut w, Vec::new());
    assert!(!w.panes.contains_key(&a));
    assert_eq!(w.footer().in_english(), Some(format!("kai ended `sh` in {api}")));
}

#[test]
fn a_daemon_that_doesnt_say_who_ended_it_has_it_said_to_have_ended() {
    let (mut w, _, t) = one_watched();
    let api = session(&w);
    ended_and_closed_there(&mut w, &t, None);
    assert_eq!(w.footer().in_english(), Some(format!("`sh` in {api} ended")));
    // From one that says: it ended by itself, and its pane showed it.
    let (mut w, _, t) = one_watched();
    checks_ends(&mut w);
    ended_and_closed_there(&mut w, &t, None);
    assert_eq!(w.footer(), None);
}

#[test]
fn a_pane_gone_before_its_terminal_is_listed_ended_says_who_once_it_is() {
    let (mut w, a, t) = one_watched();
    checks_ends(&mut w);
    let api = session(&w);
    // Closed there at the end's answer: its program hasn't exited yet. (An
    // Editor here, whose device gives the session no layout of its own.)
    let mut sessions = listed_again(w.local_sessions());
    sessions[0].structure.tabs.clear();
    sessions[0].role = Role::Editor;
    Workspace::on_sessions(&mut w, sessions);
    assert!(!w.panes.contains_key(&a), "its pane goes");
    assert_eq!(w.footer(), None);
    ended_and_closed_there(&mut w, &t, Some(kai()));
    assert_eq!(w.footer().in_english(), Some(format!("kai ended `sh` in {api}")));
}

#[test]
fn a_machine_that_doesnt_say_who_ends_terminals_has_no_later_end_said() {
    let (mut w, a, t) = one_watched();
    // A close there that ended nothing, as an Editor's of another's
    // terminal: its program exits by itself much later.
    let mut sessions = listed_again(w.local_sessions());
    sessions[0].structure.tabs.clear();
    sessions[0].role = Role::Editor;
    Workspace::on_sessions(&mut w, sessions);
    assert!(!w.panes.contains_key(&a), "its pane goes");
    ended_and_closed_there(&mut w, &t, None);
    assert_eq!(w.footer(), None, "not told it ended, nor by whom");
}

#[test]
fn a_terminal_still_running_whose_pane_goes_there_says_nothing() {
    let (mut w, _, _) = one_watched();
    let mut sessions = listed_again(w.local_sessions());
    sessions[0].structure.tabs.clear();
    Workspace::on_sessions(&mut w, sessions);
    assert_eq!(w.footer(), None);
}

#[test]
fn this_apps_own_close_says_nothing_of_who_ended_it() {
    let mut w = connected(None, vec![]);
    w.ends_terminals = true;
    let a = started(&mut w);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    w.take_effects();
    assert!(!w.panes.contains_key(&a));
    assert_eq!(w.footer(), None);
}
