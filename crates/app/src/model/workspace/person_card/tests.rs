//! The person card in a window: opened for the key a place draws, what
//! its buttons ask and which answers it takes, and who has access read
//! for it and the Share dialog together.

mod asks;
mod places;

use super::super::super::person_card::{Controls, Open, Place, Stage};
use super::super::super::share::{Access, Asker, Changed, ShareEffect, ShareNotice};
use super::super::Effect;
use super::super::tests::{T, connected, shares, sharing_far, started};
use super::*;
use crate::language::InEnglish as _;
use crate::model::commands::Command;
use crate::model::layout::PaneId;
use crate::model::machines::Reach;
use std::time::Instant;
use yori_client::{Event, GivenSession, Member, MemberId, Role, SessionId, Trusted, TrustedMember};

fn key(n: u64) -> Fingerprint {
    Fingerprint::parse(&format!("{:016x}", 0xa000 + n)).unwrap()
}

/// A connection of someone with a key of their own.
fn member(id: u64, name: &str, role: Role, you: bool) -> Member {
    Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint: Some(key(id)),
        role,
        is_you: you,
        counted_as: None,
        this_connection: false,
    }
}

/// A live pane of this machine's ("box", an Owner's), watched by `others`
/// besides you.
fn watched(others: &[(u64, &str)]) -> (T, PaneId) {
    let mut w = connected(None, vec![]);
    let pane = started(&mut w);
    let mut watchers = vec![member(1, "box", Role::Owner, true)];
    watchers.extend(others.iter().map(|(id, name)| member(*id, name, Role::Editor, false)));
    w.on_pane_event(pane, Event::Watchers(watchers));
    w.take_effects();
    (w, pane)
}

fn session_of(w: &T, pane: PaneId) -> SessionId {
    w.panes[&pane].session.clone().unwrap()
}

/// Who has access to box: kai (2) an editor of `session`, mia (3) of
/// nothing.
fn access(session: &SessionId) -> Access {
    let grant = |sessions| TrustedMember {
        name: "kai".into(),
        fingerprint: key(2),
        since: std::time::SystemTime::UNIX_EPOCH,
        sessions,
    };
    let given = GivenSession { session: session.clone(), name: None, role: Role::Editor };
    let mut mia = grant(vec![]);
    (mia.name, mia.fingerprint) = ("mia".into(), key(3));
    Access { trusted: Trusted { devices: vec![], members: vec![grant(vec![given]), mia] }, invites: vec![] }
}

/// Kai's card open on the pane's bar, who has access read: its controls.
fn kais_card() -> (T, PaneId) {
    let (mut w, pane) = watched(&[(2, "kai"), (3, "mia")]);
    w.open_person(Place::PaneBar { pane, key: key(2) });
    w.share_turn(Instant::now());
    let local = w.machines.local_id().clone();
    let reads = shares(w.take_effects());
    assert_eq!(
        reads,
        vec![ShareEffect::Hear { machine: local.clone() }, ShareEffect::Read { machine: local.clone(), read: 1 }]
    );
    let session = session_of(&w, pane);
    w.on_share(ShareNotice::Read { machine: local, read: 1, result: Ok(access(&session)) });
    (w, pane)
}

fn stage(w: &T) -> Stage {
    match &w.win().person_card {
        Some(Open::Card(card)) => card.stage.clone(),
        other => panic!("no card: {other:?}"),
    }
}

/// The ask the last effect carried, with what asked.
fn asked_by(effects: Vec<ShareEffect>) -> Asker {
    match effects.as_slice() {
        [ShareEffect::SetRole { by, .. } | ShareEffect::Preview { by, .. } | ShareEffect::Remove { by, .. }] => *by,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_click_opens_the_card_of_the_key_drawn_there_and_nothing_for_a_key_not_drawn() {
    let (mut w, pane) = watched(&[(2, "kai"), (3, "mia")]);
    w.open_person(Place::PaneBar { pane, key: key(9) });
    assert_eq!(w.win().person_card, None, "nobody drawn with that key");
    w.open_person(Place::PaneBar { pane, key: key(2) });
    let (drawn, shown) = w.person_card_shown().expect("kai's card");
    assert_eq!((drawn.key, shown.name.in_english().as_str(), drawn.looking_in), (key(2), "kai", Some(pane)));
    // Mia leaving changes nothing of whom it is of; kai leaving ends it.
    w.on_pane_event(
        pane,
        Event::Watchers(vec![member(1, "box", Role::Owner, true), member(2, "kai", Role::Editor, false)]),
    );
    assert_eq!(w.person_card_shown().unwrap().0.key, key(2));
    w.on_pane_event(
        pane,
        Event::Watchers(vec![member(1, "box", Role::Owner, true), member(3, "mia", Role::Editor, false)]),
    );
    assert_eq!(w.person_card_shown(), None, "never whoever is drawn there now");
}

#[test]
fn opening_a_card_closes_the_menus_and_another_overlay_opening_closes_it() {
    let (mut w, pane) = watched(&[(2, "kai")]);
    w.run(Command::Jump, &[]).unwrap();
    w.open_person(Place::PaneBar { pane, key: key(2) });
    assert!(w.win().jump.is_none() && w.win().person_card.is_some());
    w.run(Command::Jump, &[]).unwrap();
    assert!(w.win().jump.is_some() && w.win().person_card.is_none());
}

#[test]
fn your_own_two_connections_are_one_avatar_and_its_card_is_yours() {
    let (mut w, pane) = watched(&[(2, "kai")]);
    // A second connection of yours on the machine's own socket: its key.
    let socket = Member {
        id: MemberId::for_tests(7),
        name: "box".into(),
        fingerprint: None,
        role: Role::Owner,
        is_you: true,
        counted_as: None,
        this_connection: false,
    };
    let mut watchers = vec![member(1, "box", Role::Owner, true), socket, member(2, "kai", Role::Editor, false)];
    watchers[0].fingerprint = None;
    w.on_pane_event(pane, Event::Watchers(watchers));
    let people = crate::model::panebar::people(&w, &w.panes[&pane]);
    let yours: Vec<_> = people.iter().filter(|a| a.you).collect();
    assert_eq!(yours.len(), 1, "{people:?}");
    w.open_person(Place::PaneBar { pane, key: yours[0].key.unwrap() });
    let (_, shown) = w.person_card_shown().unwrap();
    assert_eq!((shown.name.in_english().as_str(), shown.controls), ("you", Controls::None));
    assert!(shown.line.in_english().starts_with("box · owner"), "{:?}", shown.line);
}

#[test]
fn a_history_entry_made_at_the_machines_own_socket_is_an_owners_with_no_buttons() {
    use super::super::super::history::HistoryNotice;
    use yori_client::{Happened, HistoryEntry, HistoryPage};
    let (mut w, _) = watched(&[(2, "kai")]);
    w.run(Command::SessionHistory, &[]).unwrap();
    let tab = w.layout.stored_focus().unwrap();
    let ask = w
        .take_effects()
        .into_iter()
        .find_map(|e| match e {
            Effect::History(super::super::super::history::HistoryEffect::Read { ask, .. }) => Some(ask),
            _ => None,
        })
        .expect("read");
    let who = yori_client::Person { name: "box".into(), fingerprint: None, is_you: false, is_this_device: false };
    let entry = HistoryEntry {
        number: 1,
        at: 1_794_373_327_000,
        what: Happened::Joined { who, role: Role::Owner, invite: None },
    };
    w.on_history(HistoryNotice::Read { pane: tab, ask, result: Ok(HistoryPage { entries: vec![entry], more: false }) });
    let machine_key = Fingerprint::parse(w.machines.local_id().as_str()).unwrap();
    w.open_person(Place::History { pane: tab, entry: 1, key: machine_key });
    let (_, shown) = w.person_card_shown().expect("its card");
    assert!(shown.line.in_english().starts_with("box · owner"), "{:?}", shown.line);
    assert_eq!(shown.controls, Controls::None);
}

#[test]
fn more_lists_exactly_those_past_the_three_drawn_and_a_name_opens_its_card_there() {
    let (mut w, pane) = watched(&[(2, "kai"), (3, "mia"), (4, "noa"), (5, "raj")]);
    let more = Place::PaneBarMore { pane };
    let past: Vec<String> = w.more_people(&more).into_iter().map(|(_, a)| a.name).collect();
    assert_eq!(past.len(), 2, "four others and you, three drawn: {past:?}");
    w.open_person(more.clone());
    assert_eq!(w.win().person_card, Some(Open::List { more: more.clone() }));
    let (first, a) = w.more_people(&more)[0].clone();
    w.open_person_from_list(first.clone());
    let Some(Open::Card(card)) = &w.win().person_card else { panic!() };
    assert_eq!((&card.of, &card.at), (&first, &more), "drawn at the +N");
    assert_eq!(w.person_card_shown().unwrap().1.name.in_english(), if a.you { "you".to_string() } else { a.name });
    // Nobody past three: "+N" opens nothing.
    w.close_person_card();
    w.on_pane_event(
        pane,
        Event::Watchers(vec![member(1, "box", Role::Owner, true), member(2, "kai", Role::Editor, false)]),
    );
    assert!(w.more_people(&more).is_empty());
    w.open_person(more);
    assert_eq!(w.win().person_card, None);
}

#[test]
fn an_owner_changes_a_members_role_from_the_card_and_only_its_answer_moves_it_on() {
    let (mut w, pane) = kais_card();
    let (_, shown) = w.person_card_shown().unwrap();
    assert_eq!(shown.controls, Controls::Member { role: Role::Editor, dimmed: None });
    // Their role already: nothing asked.
    w.person_card_set_role(Role::Editor);
    assert!(shares(w.take_effects()).is_empty());
    w.person_card_set_role(Role::Viewer);
    let by = asked_by(shares(w.take_effects()));
    let Asker::Card { window, ask } = by else { panic!("{by:?}") };
    assert_eq!(stage(&w), Stage::Changing { role: Role::Viewer, ask });
    // Busy: no other choice.
    w.person_card_set_role(Role::Editor);
    assert!(shares(w.take_effects()).is_empty());
    // An answer to another ask (another card's) moves nothing.
    let local = w.machines.local_id().clone();
    let other = Asker::Card { window, ask: ask + 100 };
    w.on_share(ShareNotice::Changed {
        machine: local.clone(),
        what: Changed::Role { who: key(2) },
        by: other,
        result: Ok(()),
    });
    assert_eq!(stage(&w), Stage::Changing { role: Role::Viewer, ask });
    // Its own: shown again, and who has access read again.
    let refused = Err("kai is an owner here".into());
    w.on_share(ShareNotice::Changed {
        machine: local.clone(),
        what: Changed::Role { who: key(2) },
        by,
        result: refused,
    });
    assert_eq!(stage(&w), Stage::Shown);
    let Some(Open::Card(card)) = &w.win().person_card else { panic!() };
    assert_eq!(card.said.clone().in_english().as_deref(), Some("kai is an owner here"));
    assert!(w.win().share.is_none() && session_of(&w, pane).as_str().starts_with("term"));
}

#[test]
fn a_preview_for_a_card_closed_meanwhile_is_dropped_by_the_next_card() {
    let (mut w, pane) = kais_card();
    w.person_card_ask_remove();
    let by = asked_by(shares(w.take_effects()));
    w.person_card_escape();
    assert_eq!(w.win().person_card, None);
    w.open_person(Place::PaneBar { pane, key: key(3) });
    let local = w.machines.local_id().clone();
    // The client crate alone makes a preview: a refusal stands for any answer.
    w.on_share(ShareNotice::Previewed { machine: local, who: key(2), by, result: Err("gone".into()) });
    let Some(Open::Card(card)) = &w.win().person_card else { panic!() };
    assert_eq!((&card.stage, &card.said), (&Stage::Shown, &None), "mia's card holds no ask of that number");
}

#[test]
fn a_wait_left_when_the_buttons_go_goes_back_and_its_answer_does_nothing() {
    let (mut w, pane) = kais_card();
    w.person_card_ask_remove();
    let by = asked_by(shares(w.take_effects()));
    // Another owner removed him meanwhile: the next read gives no grant.
    let local = w.machines.local_id().clone();
    let mut gone = access(&session_of(&w, pane));
    gone.trusted.members[0].sessions.clear();
    w.on_share(ShareNotice::AccessChanged { machine: local.clone() });
    w.share_turn(Instant::now() + super::super::super::share::READ_EVERY);
    let reads = shares(w.take_effects());
    let [ShareEffect::Read { read, .. }] = reads.as_slice() else { panic!("{reads:?}") };
    w.on_share(ShareNotice::Read { machine: local.clone(), read: *read, result: Ok(gone) });
    let (_, shown) = w.person_card_shown().unwrap();
    let session = session_of(&w, pane);
    assert_eq!(
        (shown.line.in_english(), shown.controls),
        (format!("no access to {} now", session.as_str()), Controls::None)
    );
    w.share_turn(Instant::now());
    assert_eq!(stage(&w), Stage::Shown);
    w.on_share(ShareNotice::Previewed { machine: local, who: key(2), by, result: Err("gone".into()) });
    let Some(Open::Card(card)) = &w.win().person_card else { panic!() };
    assert_eq!(card.said, None, "nothing waits for it now");
    w.person_card_remove();
    assert!(shares(w.take_effects()).is_empty());
}

#[test]
fn only_the_awaited_read_is_taken_and_one_read_serves_a_dialog_and_a_card() {
    let (mut w, pane) = watched(&[(2, "kai")]);
    w.open_person(Place::PaneBar { pane, key: key(2) });
    w.share_turn(Instant::now());
    let local = w.machines.local_id().clone();
    w.take_effects();
    w.on_share(ShareNotice::AccessChanged { machine: local.clone() });
    let read = access(&session_of(&w, pane));
    w.on_share(ShareNotice::Read { machine: local.clone(), read: 1, result: Ok(read) });
    w.share_turn(Instant::now() + super::super::super::share::READ_EVERY);
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Read { machine: local.clone(), read: 2 }]);
    // The first's answer again, late: dropped.
    let empty = Access { trusted: Trusted { devices: vec![], members: vec![] }, invites: vec![] };
    w.on_share(ShareNotice::Read { machine: local.clone(), read: 1, result: Ok(empty) });
    assert!(w.access_of(&local).is_some_and(|a| !a.trusted.members.is_empty()), "the newer stands");
    // The Share dialog on the same machine reads nothing more.
    w.close_person_card();
    w.focus(pane);
    w.run(Command::Share, &[]).unwrap();
    w.share_turn(Instant::now());
    assert!(shares(w.take_effects()).is_empty(), "one entry, heard and read already");
    // Both closed: heard no more.
    w.win_mut().share = None;
    w.share_turn(Instant::now());
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::StopHearing { machine: local }]);
}

#[test]
fn a_dialog_on_one_machine_and_a_card_on_another_are_both_heard() {
    let (mut w, build) = sharing_far();
    let far = w.layout.stored_focus().unwrap();
    let local = w.machines.local_id().clone();
    // A session of this machine's open too, kai watching it.
    w.on_sessions(vec![super::super::tests::terminal("near", yori_client::TerminalState::Running)]);
    w.run(Command::OpenSession, &["near".into(), "laptop".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    assert_eq!(w.panes[&pane].machine, local);
    w.on_pane_event(
        pane,
        Event::Watchers(vec![member(1, "box", Role::Owner, true), member(2, "kai", Role::Editor, false)]),
    );
    w.focus(far);
    w.run(Command::Share, &[]).unwrap();
    w.share_turn(Instant::now());
    w.take_effects();
    // The dialog closes the card: one at a time in a window. Another
    // window's card goes on beside it.
    let second = w.new_window().unwrap();
    w.enter(second);
    w.open_person(Place::PaneBar { pane, key: key(2) });
    w.share_turn(Instant::now());
    let heard = shares(w.take_effects());
    assert_eq!(
        heard,
        vec![ShareEffect::Hear { machine: local.clone() }, ShareEffect::Read { machine: local, read: 2 }]
    );
    assert!(w.access_reads.contains_key(&build), "the dialog's still heard");
}

#[test]
fn no_read_goes_while_the_cards_machine_cant_be_asked() {
    let (mut w, build) = sharing_far();
    let far = w.layout.stored_focus().unwrap();
    w.on_pane_event(
        far,
        Event::Watchers(vec![member(1, "box", Role::Owner, true), member(2, "kai", Role::Editor, false)]),
    );
    w.on_machine_reach(&build, Reach::NotAnswering);
    w.open_person(Place::PaneBar { pane: far, key: key(2) });
    w.share_turn(Instant::now());
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Hear { machine: build.clone() }]);
    assert_eq!(w.person_card_shown().unwrap().1.controls, Controls::None, "nothing read yet");
    // It answers again on the same client: read once, then.
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.share_turn(Instant::now());
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Read { machine: build, read: 1 }]);
    w.share_turn(Instant::now());
    assert_eq!(shares(w.take_effects()), vec![], "one read");
}

#[test]
fn a_background_windows_dialog_gets_its_answer() {
    let (mut w, build) = sharing_far();
    let first = w.layout.current();
    w.run(Command::Share, &[]).unwrap();
    w.share_ask_remove(key(2));
    let by = asked_by(shares(w.take_effects()));
    assert!(matches!(by, Asker::Dialog { window, .. } if window == first), "{by:?}");
    let second = w.new_window().unwrap();
    w.enter(second);
    w.on_share(ShareNotice::Previewed {
        machine: build,
        who: key(2),
        by,
        result: Err("kai isn't trusted here".into()),
    });
    let dialog = w.windows[&first].share.as_ref().unwrap();
    assert_eq!(dialog.said.clone().in_english().as_deref(), Some("kai isn't trusted here"));
    assert!(w.win().share.is_none());
}

#[test]
fn a_card_on_a_machine_shared_with_you_reads_nothing() {
    let (mut w, _, kai_box) = super::super::tests::with_machines();
    w.on_machine_reach(&kai_box, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_sessions(&kai_box, vec![super::super::tests::terminal("pair", yori_client::TerminalState::Running)]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.on_pane_event(
        pane,
        Event::Watchers(vec![member(1, "laptop", Role::Editor, true), member(2, "kai", Role::Owner, false)]),
    );
    w.take_effects();
    w.open_person(Place::PaneBar { pane, key: key(2) });
    assert!(w.person_card_shown().is_some());
    w.share_turn(Instant::now());
    assert!(shares(w.take_effects()).is_empty(), "a member can't read who has access");
    assert!(!w.access_reads.contains_key(&kai_box));
}

#[test]
fn an_input_methods_text_is_held_off_while_a_card_or_the_pane_menu_is_open() {
    let (mut w, pane) = watched(&[(2, "kai")]);
    assert!(!w.typing_held_off());
    w.open_pane_menu(pane, (10.0, 10.0), None);
    assert!(w.typing_held_off(), "the pane menu");
    w.open_person(Place::PaneBar { pane, key: key(2) });
    assert!(w.win().pane_menu.is_none() && w.typing_held_off(), "kai's card");
    w.close_person_card();
    assert!(!w.typing_held_off());
}
