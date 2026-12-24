//! Each place an avatar is drawn opens the card of the key drawn there,
//! and the card finds nobody once that place no longer draws them.

use super::super::super::super::chat::{ChatKey, ChatNotice};
use super::super::super::super::person_card::SidebarRow;
use super::super::super::tests::{kai_gives, terminal, with_machines};
use super::*;
use crate::model::machines::MachineId;
use yori_client::session_chat::{ChatEvent, ChatStatus, DeviceNames, Entry, Happened, MessageNumber, Placed, Standing};
use yori_client::{Session, TerminalId, TerminalState};

/// `api` on this machine with two terminals, kai (2) watching `one` and
/// mia (3) watching `two`.
fn api_watched() -> Vec<Session> {
    let mut api = terminal("api", TerminalState::Running);
    let mut two = api.terminals[0].clone();
    api.terminals[0].id = TerminalId::new("one");
    api.terminals[0].watchers = vec![member(2, "kai", Role::Editor, false)];
    two.id = TerminalId::new("two");
    two.watchers = vec![member(3, "mia", Role::Editor, false)];
    api.terminals.push(two);
    vec![api]
}

fn on_api(machine: &MachineId, row: Option<&str>, key: Fingerprint) -> Place {
    let row = SidebarRow { terminal: row.map(TerminalId::new), pin: None };
    Place::Session { machine: machine.clone(), session: SessionId::new("api"), row, key }
}

#[test]
fn a_sessions_row_and_its_terminals_rows_open_whom_they_draw_and_a_rows_card_goes_with_its_terminal() {
    let mut w = connected(None, api_watched());
    let box_ = w.machines.local_id().clone();
    w.open_person(on_api(&box_, None, key(9)));
    assert_eq!(w.win().person_card, None, "nobody of that key in api");
    w.open_person(on_api(&box_, None, key(3)));
    assert_eq!(w.person_card_shown().expect("mia's card").0.key, key(3));
    // A terminal's row draws everyone in its session.
    w.open_person(on_api(&box_, Some("two"), key(2)));
    let (drawn, shown) = w.person_card_shown().expect("kai's card");
    assert_eq!((drawn.key, shown.name.in_english().as_str()), (key(2), "kai"));
    // `two` ends; kai is still in api (the session's row still draws him),
    // but the row the card was opened from is gone, and so is the card.
    let mut sessions = api_watched();
    sessions[0].terminals.pop();
    w.on_sessions(sessions);
    assert_eq!(w.person_card_shown(), None, "never at a row that isn't drawn");
    w.open_person(on_api(&box_, None, key(2)));
    assert_eq!(w.person_card_shown().expect("from the session's own row").0.key, key(2));
}

#[test]
fn the_owner_of_a_machine_sharing_a_session_opens_while_its_row_is_drawn() {
    let (mut w, _, kai_box) = with_machines();
    let other = Place::SharedOwner { machine: kai_box.clone(), session: SessionId::new("solo") };
    w.open_person(other);
    assert_eq!(w.win().person_card, None, "kai-box doesn't share solo");
    w.open_person(Place::SharedOwner { machine: kai_box.clone(), session: SessionId::new("pair") });
    let (drawn, shown) = w.person_card_shown().expect("kai-box's owner");
    assert_eq!(
        (drawn.key, drawn.owners, shown.name.in_english().as_str()),
        (Fingerprint::parse(kai_box.as_str()).unwrap(), true, "kai-box")
    );
    // No longer shared: the row goes, and the card with it.
    w.on_machines(vec![dialed_kai_box(yori_client::Gives::Sessions(vec![]))]);
    assert_eq!(w.person_card_shown(), None);
    w.on_machines(vec![dialed_kai_box(kai_gives())]);
    assert!(w.person_card_shown().is_some(), "drawn again, the same key");
}

fn dialed_kai_box(gives: yori_client::Gives) -> yori_client::Machine {
    super::super::super::tests::dialed("kai-box", 4, gives)
}

#[test]
fn an_asker_on_the_drivers_card_opens_while_they_ask() {
    let (mut w, pane) = watched(&[(2, "kai"), (3, "mia")]);
    w.on_pane_event(pane, Event::Driver(Some(member(1, "box", Role::Owner, true))));
    let kai = member(2, "kai", Role::Editor, false);
    w.open_person(Place::Asker { pane, key: key(2) });
    assert_eq!(w.win().person_card, None, "kai isn't asking");
    w.on_pane_event(pane, Event::Asking(vec![kai.clone()]));
    w.open_person(Place::Asker { pane, key: key(3) });
    assert_eq!(w.win().person_card, None, "mia isn't the asker drawn");
    w.open_person(Place::Asker { pane, key: key(2) });
    assert_eq!(w.person_card_shown().expect("kai's card").0.key, key(2));
    w.on_pane_event(pane, Event::Asking(vec![]));
    assert_eq!(w.person_card_shown(), None, "kai asks no more");
}

const ME: [u8; 32] = [1; 32];
const KAI: [u8; 32] = [2; 32];
const SAM: [u8; 32] = [5; 32];

/// This machine's session chat, open, with this machine (an Owner's
/// device) and kai (an editor) in it, and sam, who sent a message
/// once, no longer.
fn chatting() -> (T, ChatKey) {
    let (mut w, _) = connected_one_focused();
    w.run(Command::Chat, &[]).unwrap();
    let chat = w.chat_key_here().unwrap();
    let names = DeviceNames::for_tests(ME, &[(KAI, "kai"), (SAM, "sam")]);
    w.on_chat(ChatNotice::Names { key: chat.clone(), names });
    let status = ChatStatus {
        standing: Standing::Inside,
        devices: vec![ME, KAI],
        waiting: vec![],
        held_back: vec![],
        restarted: None,
        roles: vec![(ME, Role::Owner), (KAI, Role::Editor)],
        unread: 0,
        adding: vec![],
    };
    w.on_chat(ChatNotice::Event { key: chat.clone(), event: ChatEvent::Status(status) });
    for (order, sender) in [(1, ME), (2, KAI), (3, SAM)] {
        let number = said(sender, order);
        let what = Happened::Message { number, sent_at: 5, text: "hi".into(), terminal: None };
        let event = ChatEvent::Kept(Entry { placed: Placed::Ordered { order, at: 5 }, what });
        w.on_chat(ChatNotice::Event { key: chat.clone(), event });
    }
    w.take_effects();
    (w, chat)
}

fn connected_one_focused() -> (T, PaneId) {
    let mut w = connected(None, vec![]);
    let pane = started(&mut w);
    w.win_mut().window_focused = true;
    (w, pane)
}

fn said(sender: [u8; 32], counter: u64) -> MessageNumber {
    MessageNumber { chat: vec![1], sender, counter }
}

#[test]
fn a_sender_opens_as_their_avatar_draws_them_owners_as_the_machine_others_by_their_device() {
    let (mut w, chat) = chatting();
    let sender = |first| Place::ChatSender { chat: chat.clone(), first };
    w.open_person(sender(said(KAI, 9)));
    assert_eq!(w.win().person_card, None, "no group starts with a message the chat doesn't hold");
    let device = |d: [u8; 32]| DeviceNames::for_tests(ME, &[(KAI, "kai"), (SAM, "sam")]).of_device(&d).fingerprint;
    let machine = Fingerprint::parse(w.machines.local_id().as_str()).unwrap();
    for (first, key, owners) in
        [(said(ME, 1), machine, true), (said(KAI, 2), device(KAI), false), (said(SAM, 3), device(SAM), false)]
    {
        w.open_person(sender(first.clone()));
        let (drawn, _) = w.person_card_shown().unwrap_or_else(|| panic!("{first:?}"));
        assert_eq!((drawn.key, drawn.owners), (key, owners), "{first:?}");
    }
}

#[test]
fn a_person_in_the_chats_people_opens_while_they_are_among_them() {
    let (mut w, chat) = chatting();
    let kai = DeviceNames::for_tests(ME, &[(KAI, "kai")]).of_device(&KAI).fingerprint;
    w.open_person(Place::ChatPerson { chat: chat.clone(), key: key(9) });
    assert_eq!(w.win().person_card, None);
    w.open_person(Place::ChatPerson { chat: chat.clone(), key: kai });
    assert_eq!(w.person_card_shown().expect("kai's card").1.name.in_english(), "kai");
    let status = ChatStatus {
        standing: Standing::Inside,
        devices: vec![ME],
        waiting: vec![],
        held_back: vec![],
        restarted: None,
        roles: vec![(ME, Role::Owner)],
        unread: 0,
        adding: vec![],
    };
    w.on_chat(ChatNotice::Event { key: chat, event: ChatEvent::Status(status) });
    assert_eq!(w.person_card_shown(), None, "kai left the chat");
}
