//! The chats the app watches by itself: an owner's shared sessions and a
//! member's every session, none before the held answer, the held chats
//! first then the listing's order, at most 64 on a machine (each chat once,
//! a person's never counted), a freed slot filled by the next listing, and
//! a watch that ended opened again only as its session meets the rule anew
//! or the machine is reached.

use super::super::super::super::chat::{MOST_OWN, Watch};
use super::super::super::Workspace;
use super::super::super::tests::terminal;
use super::*;
use yori_client::{Role, Session, SessionId, TerminalState};

/// A session `id` as this machine's daemon lists it: this home's role
/// there `role`, and whether it is shared.
fn session(id: &str, role: Role, shared: bool) -> Session {
    Session { role, shared, ..terminal(id, TerminalState::Running) }
}

/// Sessions `s<from>` up to `s<to>` (not included), an owner's and shared.
fn shared(from: usize, to: usize) -> Vec<Session> {
    (from..to).map(|i| session(&format!("s{i}"), Role::Owner, true)).collect()
}

/// This machine, connected, with no session listed yet.
fn reached() -> T {
    let mut w = connected(None, vec![]);
    w.take_effects();
    w
}

/// This machine says this home holds the chats of `sessions` there.
fn held(w: &mut T, sessions: &[&str]) {
    let machine = w.machines.local_id().clone();
    let sessions = Ok(sessions.iter().map(|s| SessionId::new(*s)).collect());
    w.on_chat(ChatNotice::Held { machine, sessions });
}

/// The sessions whose chats the model asked to open, in order, and how
/// many log lines it asked for.
fn opened_and_logged(w: &mut T) -> (Vec<String>, usize) {
    let effects = chats(w.take_effects());
    let opened = effects
        .iter()
        .filter_map(|e| if let ChatEffect::Open(k) = e { Some(k.session.as_str().to_string()) } else { None })
        .collect();
    let logged = effects.iter().filter(|e| matches!(e, ChatEffect::Capped(_))).count();
    (opened, logged)
}

fn opened(w: &mut T) -> Vec<String> {
    opened_and_logged(w).0
}

fn key(w: &T, session: &str) -> ChatKey {
    ChatKey { machine: w.machines.local_id().clone(), session: SessionId::new(session) }
}

/// `session`'s watch ends.
fn ends(w: &mut T, session: &str) {
    let key = key(w, session);
    w.on_chat(ChatNotice::NotOpened { key, why: "the chat stopped here".into() });
}

fn names(from: usize, to: usize) -> Vec<String> {
    (from..to).map(|i| format!("s{i}")).collect()
}

#[test]
fn none_is_watched_before_the_held_answer_then_held_chats_first_then_the_listings_order() {
    let mut w = reached();
    Workspace::on_sessions(&mut w, shared(0, 3));
    assert_eq!(opened(&mut w), Vec::<String>::new(), "the held answer hasn't come");
    held(&mut w, &["s2", "gone"]);
    assert_eq!(opened(&mut w), ["s2", "gone", "s0", "s1"]);
}

#[test]
fn an_owners_shared_sessions_are_watched_and_solo_ones_only_once_shared() {
    let mut w = reached();
    held(&mut w, &[]);
    let listing = vec![session("a", Role::Owner, true), session("b", Role::Owner, false)];
    Workspace::on_sessions(&mut w, listing.clone());
    assert_eq!(opened(&mut w), ["a"]);
    Workspace::on_sessions(&mut w, listing);
    assert_eq!(opened(&mut w), Vec::<String>::new(), "the same listing: nothing more");
    Workspace::on_sessions(&mut w, vec![session("a", Role::Owner, true), session("b", Role::Owner, true)]);
    assert_eq!(opened(&mut w), ["b"], "b became shared");
}

#[test]
fn a_viewers_and_an_editors_sessions_are_watched() {
    let mut w = reached();
    held(&mut w, &[]);
    Workspace::on_sessions(&mut w, vec![session("v", Role::Viewer, true), session("e", Role::Editor, true)]);
    assert_eq!(opened(&mut w), ["v", "e"]);
}

#[test]
fn past_64_the_rest_wait_and_the_log_says_so_once() {
    let mut w = reached();
    held(&mut w, &[]);
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 1));
    assert_eq!(opened_and_logged(&mut w), (names(0, MOST_OWN), 1));
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 2));
    assert_eq!(opened_and_logged(&mut w), (vec![], 0), "said once for the machine");
}

#[test]
fn held_and_listed_chats_count_once_each_toward_64() {
    let mut w = reached();
    let held_ones: Vec<String> =
        ["h0", "h1", "h2", "h3", "h4"].into_iter().map(String::from).chain(names(0, 5)).collect();
    held(&mut w, &held_ones.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(opened(&mut w), held_ones, "held first, before any listing");
    Workspace::on_sessions(&mut w, shared(0, 70));
    let listed = opened(&mut w);
    assert_eq!(listed, names(5, 59), "s0 to s4 are held, counted once: 10 held and 54 listed");
    w.on_connected();
    assert_eq!(opened(&mut w), Vec::<String>::new(), "reached again: all 64 slots are taken");
}

#[test]
fn sessions_leaving_the_rule_keep_their_slots_while_watched_and_come_back_without_taking_more() {
    let mut w = reached();
    held(&mut w, &[]);
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN));
    w.take_effects();
    let solo = (0..MOST_OWN).map(|i| session(&format!("s{i}"), Role::Owner, false));
    Workspace::on_sessions(&mut w, solo.chain(shared(MOST_OWN, 2 * MOST_OWN)).collect());
    assert_eq!(opened_and_logged(&mut w), (vec![], 1), "the 64 still watched hold every slot");
    let machine = w.machines.local_id().clone();
    let watching = |w: &T| w.chats.iter().filter(|(_, c)| matches!(c.watch, Watch::Opening | Watch::Open)).count();
    assert_eq!(watching(&w), MOST_OWN);
    Workspace::on_sessions(&mut w, shared(0, 2 * MOST_OWN));
    assert_eq!(opened(&mut w), Vec::<String>::new(), "shared again: theirs once more, no slot taken");
    assert!(w.chats.own.contains(&key(&w, "s0")) && w.chats.own.iter().all(|k| k.machine == machine));
    assert_eq!(watching(&w), MOST_OWN);
}

#[test]
fn a_chat_a_person_opens_is_watched_past_64_and_never_counted() {
    let mut w = reached();
    held(&mut w, &[]);
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 2));
    w.take_effects();
    let past = key(&w, "s65");
    w.show_chat(&past, Shows::Open);
    assert_eq!(opened(&mut w), ["s65"], "a click past the bound");
    let first = key(&w, "s0");
    w.show_chat(&first, Shows::Open);
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 2));
    assert_eq!(opened(&mut w), ["s64"], "s0 is the person's now: its slot is free");
}

#[test]
fn a_freed_slot_is_filled_by_the_next_listing_and_the_ended_watch_stays_over() {
    let mut w = reached();
    held(&mut w, &[]);
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 1));
    w.take_effects();
    ends(&mut w, "s0");
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 1));
    assert_eq!(opened(&mut w), ["s64"]);
    assert!(matches!(w.chats.get(&key(&w, "s0")).unwrap().watch, Watch::Over(_)), "never asked again by a listing");
}

#[test]
fn reached_again_the_apps_own_over_watches_open_again_within_64() {
    let mut w = reached();
    held(&mut w, &[]);
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 1));
    w.take_effects();
    ends(&mut w, "s0");
    ends(&mut w, "s1");
    w.on_connected();
    assert_eq!(opened(&mut w), ["s0", "s1"], "first in the order, and s64 still waits");
}

#[test]
fn a_watch_that_ended_opens_again_only_once_its_session_meets_the_rule_anew() {
    let mut w = reached();
    held(&mut w, &[]);
    Workspace::on_sessions(&mut w, vec![session("a", Role::Editor, true)]);
    w.take_effects();
    ends(&mut w, "a");
    Workspace::on_sessions(&mut w, vec![session("a", Role::Editor, true)]);
    assert_eq!(opened(&mut w), Vec::<String>::new(), "nothing changed: no loop");
    Workspace::on_sessions(&mut w, vec![]);
    Workspace::on_sessions(&mut w, vec![session("a", Role::Editor, true)]);
    assert_eq!(opened(&mut w), ["a"], "invited again");
}

#[test]
fn a_forgotten_machine_takes_its_records_with_it() {
    let mut w = reached();
    held(&mut w, &["s0"]);
    Workspace::on_sessions(&mut w, shared(0, MOST_OWN + 1));
    let first = key(&w, "s1");
    w.show_chat(&first, Shows::Open);
    let machine = w.machines.local_id().clone();
    w.chats.forget_machine(&machine);
    let mine = |k: &ChatKey| k.machine == machine;
    assert!(!w.chats.held.contains_key(&machine) && !w.chats.capped.contains(&machine));
    assert!(!w.chats.own.iter().any(mine) && !w.chats.by_person.iter().any(mine));
}
