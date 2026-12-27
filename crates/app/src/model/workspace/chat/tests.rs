//! The chat panels in a window: opening and
//! closing, expanding, a window too narrow for the panel, the chat button
//! on a session's panes, what the person reads and when it is said,
//! notifications, the unread count on the session's row, the chats this
//! home holds, the composer's keys and the cards' requests.

mod button;
mod own;

use super::super::super::chat::panel::{Hit, PanelPlace, Shows};
use super::super::super::chat::{ChatEffect, ChatKey, ChatNotice};
use super::super::super::commands::Command;
use super::super::super::layout::Rect;
use super::super::super::settings::Notify;
use super::super::tests::{T, connected, connected_one, started};
use super::super::{Effect, PaneId};
use crate::language::InEnglish as _;
use yori_client::session_chat::{ChatEvent, ChatStatus, DeviceNames, Entry, Happened, MessageNumber, Placed, Standing};

const ME: [u8; 32] = [1; 32];
const KAI: [u8; 32] = [2; 32];

fn chats(effects: Vec<Effect>) -> Vec<ChatEffect> {
    effects
        .into_iter()
        .filter_map(|e| match e {
            Effect::Chat(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// A session's pane focused, its window focused and shown, its chat
/// panel opened, drawn, and told it is inside, with KAI in it.
fn opened() -> (T, PaneId, ChatKey) {
    let (mut w, pane) = connected_one();
    w.win_mut().window_focused = true;
    w.run(Command::Chat, &[]).unwrap();
    drawn(&mut w);
    let key = w.chat_key_here().unwrap();
    assert_eq!(chats(w.take_effects()), [ChatEffect::Open(key.clone())]);
    w.on_chat(ChatNotice::Names { key: key.clone(), names: DeviceNames::for_tests(ME, &[(KAI, "kai")]) });
    tell(&mut w, &key, ChatEvent::Status(status(0)));
    tell(&mut w, &key, ChatEvent::UpToDate);
    (w, pane, key)
}

/// The UI measures the window: the panel shown, if one is, goes beside
/// the panes, as it does in a window with room for it.
fn drawn(w: &mut T) {
    let mut g = w.win().geometry.unwrap();
    g.chat = w.chat_shown().map(|(_, p)| PanelPlace::Beside(Rect::new(1000.0, 44.0, 360.0, 848.0), p.shows));
    w.set_geometry(g);
}

/// The UI measures a window too narrow for the panel shown.
fn too_narrow(w: &mut T) {
    let mut g = w.win().geometry.unwrap();
    g.chat = Some(PanelPlace::NoRoom);
    w.set_geometry(g);
}

fn status(unread: u64) -> ChatStatus {
    ChatStatus {
        standing: Standing::Inside,
        devices: vec![ME, KAI],
        waiting: vec![],
        held_back: vec![],
        restarted: None,
        roles: vec![(ME, yori_client::Role::Owner), (KAI, yori_client::Role::Editor)],
        unread,
        adding: vec![],
    }
}

fn tell(w: &mut T, key: &ChatKey, event: ChatEvent) {
    w.on_chat(ChatNotice::Event { key: key.clone(), event });
}

fn said_by_kai(order: u64) -> ChatEvent {
    let number = MessageNumber { chat: vec![1], sender: KAI, counter: order };
    let what = Happened::Message { number, sent_at: 5, text: format!("hello {order}\nmore"), terminal: None };
    ChatEvent::Kept(Entry { placed: Placed::Ordered { order, at: 5 }, what })
}

fn reads(w: &mut T) -> Vec<u64> {
    chats(w.take_effects())
        .into_iter()
        .filter_map(|e| if let ChatEffect::Read { through, .. } = e { Some(through) } else { None })
        .collect()
}

#[test]
fn the_key_opens_the_panel_with_the_keyboard_and_closes_it_again() {
    let (mut w, _, key) = opened();
    assert_eq!(w.chat_shown().map(|(k, p)| (k, p.shows)), Some((key.clone(), Shows::Open)));
    assert!(w.chat_typing());
    w.run(Command::Chat, &[]).unwrap();
    assert!(w.chat_shown().is_none(), "closed while its composer had the keyboard");
    w.run(Command::Chat, &[]).unwrap();
    assert!(w.chat_shown().is_some());
    assert!(chats(w.take_effects()).is_empty(), "the chat is open already: asked once");
    w.win_mut().chat.typing = false;
    w.run(Command::Chat, &[]).unwrap();
    assert!(w.chat_shown().is_some() && w.chat_typing(), "open without the keyboard: it takes it");
}

#[test]
fn a_tab_with_no_session_has_no_chat_to_open() {
    let (mut w, _) = connected_one();
    w.run(Command::Settings, &[]).unwrap();
    assert!(w.run(Command::Chat, &[]).is_err());
}

#[test]
fn expand_takes_the_room_and_goes_back_beside_the_panes() {
    let (mut w, _, _) = opened();
    w.run(Command::ExpandChat, &[]).unwrap();
    assert_eq!(w.chat_shown().unwrap().1.shows, Shows::Expanded);
    w.chat_click(Hit::Expand).unwrap();
    assert_eq!(w.chat_shown().unwrap().1.shows, Shows::Open, "back beside the panes");
    w.run(Command::ExpandChat, &[]).unwrap();
    w.win_mut().chat.typing = false;
    w.run(Command::Chat, &[]).unwrap();
    assert_eq!(w.chat_shown().unwrap().1.shows, Shows::Expanded, "the key gives it the keyboard, expanded still");
    w.run(Command::Chat, &[]).unwrap();
    w.run(Command::Chat, &[]).unwrap();
    assert_eq!(w.chat_shown().unwrap().1.shows, Shows::Open, "closed, it opens beside the panes");
}

#[test]
fn collapse_closes_the_panel_by_its_button_and_by_its_command() {
    for collapse in [|w: &mut T| w.chat_click(Hit::Collapse), |w: &mut T| w.run(Command::CollapseChat, &[])] {
        let (mut w, _, _) = opened();
        collapse(&mut w).unwrap();
        assert!(w.chat_shown().is_none(), "closed: no third state");
        assert!(!w.chat_typing(), "the panes have the keyboard");
        w.run(Command::Chat, &[]).unwrap();
        assert_eq!(w.chat_shown().unwrap().1.shows, Shows::Open, "the key opens it again");
        assert!(w.chat_typing());
    }
}

#[test]
fn a_window_too_narrow_for_the_panel_closes_it_and_widening_leaves_it_closed() {
    let (mut w, pane, key) = opened();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for s in &mut sessions {
        s.shared = true;
    }
    crate::model::workspace::Workspace::on_sessions(&mut w, sessions);
    w.run(Command::ExpandChat, &[]).unwrap();
    tell(&mut w, &key, ChatEvent::Status(status(2)));
    too_narrow(&mut w);
    assert!(w.chat_shown().is_none(), "closed, expanded or not");
    assert!(!w.chat_typing(), "no key goes to a composer nobody sees");
    let button = w.chat_button(&w.panes[&pane]).map(|b| (b.unread, b.pressed));
    assert_eq!(button, Some((2, false)), "the button and count stay");
    drawn(&mut w);
    assert!(w.chat_shown().is_none(), "a wider window opens nothing by itself");
}

#[test]
fn what_is_seen_is_read_through_its_newest_entry_once() {
    let (mut w, _, key) = opened();
    tell(&mut w, &key, said_by_kai(4));
    assert_eq!(reads(&mut w), [4]);
    assert_eq!(reads(&mut w), Vec::<u64>::new(), "said once");
    tell(&mut w, &key, said_by_kai(6));
    assert_eq!(reads(&mut w), [6]);
}

#[test]
fn what_was_kept_before_the_status_is_read_once_the_home_is_told_it_is_inside() {
    let (mut w, pane) = connected_one();
    w.win_mut().window_focused = true;
    w.run(Command::Chat, &[]).unwrap();
    drawn(&mut w);
    let key = w.chat_key_here().unwrap();
    w.take_effects();
    w.on_chat(ChatNotice::Names { key: key.clone(), names: DeviceNames::for_tests(ME, &[(KAI, "kai")]) });
    tell(&mut w, &key, said_by_kai(5));
    assert!(reads(&mut w).is_empty(), "no status yet: the read would go nowhere");
    tell(&mut w, &key, ChatEvent::Status(status(1)));
    assert_eq!(reads(&mut w), [5]);
    let _ = pane;
}

#[test]
fn opening_the_panel_in_a_window_too_narrow_for_it_says_why_in_the_footer() {
    let (mut w, _, _) = opened();
    w.run(Command::CollapseChat, &[]).unwrap();
    drawn(&mut w);
    assert_eq!(w.win().message, None);
    w.run(Command::Chat, &[]).unwrap();
    too_narrow(&mut w);
    assert!(w.chat_shown().is_none());
    let said = "make the window wider to chat";
    assert_eq!(w.message_says().as_deref(), Some(said));
    let short = w.win().message_short.as_ref().map(|(_, short)| short.in_english());
    assert_eq!(short.as_deref(), Some("too narrow to chat"), "where the footer has no room for it all");
}

#[test]
fn nothing_is_read_while_closed_not_drawn_yet_scrolled_up_on_people_or_out_of_view() {
    let (mut w, _, key) = opened();
    w.run(Command::CollapseChat, &[]).unwrap();
    drawn(&mut w);
    tell(&mut w, &key, said_by_kai(2));
    assert!(reads(&mut w).is_empty(), "closed");
    w.run(Command::Chat, &[]).unwrap();
    assert!(reads(&mut w).is_empty(), "open, and not drawn beside the panes yet");
    too_narrow(&mut w);
    w.run(Command::Chat, &[]).unwrap();
    assert!(reads(&mut w).is_empty(), "opened again in a window with no room for it");
    drawn(&mut w);
    w.chat_scroll(100.0, 500.0);
    assert!(reads(&mut w).is_empty(), "scrolled up from the newest");
    w.chat_scroll(-100.0, 500.0);
    w.chat_click(Hit::People).unwrap();
    assert!(reads(&mut w).is_empty(), "people and devices");
    w.chat_click(Hit::Back).unwrap();
    w.win_mut().window_focused = false;
    assert!(reads(&mut w).is_empty(), "no window of the app focused");
    w.win_mut().window_focused = true;
    assert_eq!(reads(&mut w), [2]);
}

#[test]
fn a_message_out_of_view_notifies_and_reading_it_anywhere_withdraws_it() {
    let (mut w, _, key) = opened();
    w.run(Command::CollapseChat, &[]).unwrap();
    tell(&mut w, &key, said_by_kai(3));
    let note = w.notifications.last.clone().expect("a notification");
    assert_eq!(note.kind, super::super::notify::Kind::Chat);
    assert_eq!(note.title, format!("kai in {}", w.chat_session_name(&key)));
    assert!(note.body.starts_with("hello 3\non "), "{}", note.body);
    tell(&mut w, &key, ChatEvent::Status(status(1)));
    assert_eq!(w.chat_unread(&key.machine, &key.session), 1, "the row's count");
    w.take_effects();
    assert_eq!(w.notifications.showing().count(), 1);
    tell(&mut w, &key, ChatEvent::Status(status(0)));
    w.take_effects();
    assert_eq!(w.notifications.showing().count(), 0, "read on another device");
}

#[test]
fn a_message_heard_before_its_count_keeps_its_notification() {
    let (mut w, _, key) = opened();
    w.run(Command::CollapseChat, &[]).unwrap();
    tell(&mut w, &key, ChatEvent::Status(status(0)));
    tell(&mut w, &key, said_by_kai(3));
    w.take_effects();
    assert_eq!(w.notifications.showing().count(), 1, "the count still says what it was before the message");
    tell(&mut w, &key, ChatEvent::Status(status(1)));
    w.take_effects();
    assert_eq!(w.notifications.showing().count(), 1);
}

#[test]
fn a_message_from_the_persons_own_other_device_notifies_nobody() {
    let (mut w, _, key) = opened();
    w.run(Command::CollapseChat, &[]).unwrap();
    let owners = vec![(ME, yori_client::Role::Owner), (KAI, yori_client::Role::Owner)];
    tell(&mut w, &key, ChatEvent::Status(ChatStatus { roles: owners, ..status(0) }));
    tell(&mut w, &key, said_by_kai(3));
    assert_eq!(w.notifications.shown, 0);
}

#[test]
fn nothing_notifies_while_seen_or_with_notifications_off() {
    let (mut w, _, key) = opened();
    tell(&mut w, &key, said_by_kai(3));
    assert_eq!(w.notifications.shown, 0, "seen");
    w.run(Command::CollapseChat, &[]).unwrap();
    w.notifications.setting = Notify::Off;
    tell(&mut w, &key, said_by_kai(4));
    assert_eq!(w.notifications.shown, 0, "off");
}

#[test]
fn a_notifications_click_goes_to_the_session_with_its_chat_open() {
    let (mut w, _, key) = opened();
    w.win_mut().chat.close(&key);
    tell(&mut w, &key, said_by_kai(3));
    let id = w.notifications.last.clone().unwrap().id;
    w.notification_clicked(id).unwrap();
    assert_eq!(w.chat_shown().map(|(k, p)| (k, p.shows)), Some((key, Shows::Open)));
}

#[test]
fn the_chats_this_home_holds_are_asked_for_once_reached_and_opened() {
    let mut w = connected(None, vec![]);
    let local = w.machines.local_id().clone();
    let pane = started(&mut w);
    let session = w.panes[&pane].session.clone().unwrap();
    w.on_connected();
    let asked = chats(w.take_effects());
    assert!(!asked.iter().any(|e| matches!(e, ChatEffect::Held(_))), "asked once, at the first reach: {asked:?}");
    w.on_chat(ChatNotice::Held { machine: local.clone(), sessions: Ok(vec![session.clone()]) });
    assert_eq!(chats(w.take_effects()), [ChatEffect::Open(ChatKey { machine: local, session })]);
    assert!(w.chat_shown().is_none(), "opened for its count, its panel closed");
}

#[test]
fn enter_sends_shift_enter_starts_a_line_and_escape_gives_the_keyboard_back() {
    let (mut w, _, key) = opened();
    w.take_effects();
    for c in ["h", "i"] {
        assert!(w.chat_key(None, c, false, 100.0));
    }
    w.chat_key(Some("enter"), "", true, 100.0);
    w.chat_key(None, "!", false, 100.0);
    assert_eq!(w.chats.get(&key).unwrap().composer.text(), "hi\n!");
    w.chat_key(Some("enter"), "", false, 100.0);
    let sent = chats(w.take_effects());
    assert!(matches!(sent.as_slice(), [ChatEffect::Send { text, .. }] if text == "hi\n!"), "{sent:?}");
    w.chat_key(Some("escape"), "", false, 100.0);
    assert!(!w.chat_typing());
    assert!(!w.chat_key(None, "x", false, 100.0), "the panes have the keyboard");
}

#[test]
fn a_cards_request_is_asked_once_until_answered() {
    let (mut w, _, key) = opened();
    w.take_effects();
    let mut offered = status(0);
    offered.standing = Standing::Offered { by: KAI, the_machine: false };
    tell(&mut w, &key, ChatEvent::Status(offered));
    w.chat_click(Hit::Accept(KAI)).unwrap();
    w.chat_click(Hit::Accept(KAI)).unwrap();
    assert_eq!(chats(w.take_effects()), [ChatEffect::Accept { key: key.clone(), device: KAI }]);
    w.on_chat(ChatNotice::Accepted { key: key.clone(), outcome: Err("the chat isn't open here now".into()) });
    assert_eq!(
        w.chats.get(&key).unwrap().card_said.clone().in_english().as_deref(),
        Some("the chat isn't open here now")
    );
}
