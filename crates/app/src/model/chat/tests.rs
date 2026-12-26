//! The chat model's states: every entry, people grouped by role, the
//! machine away, a chat over, and messages sent, said and refused.
//! [`cards`] has where this home stands and what waits for the person.

mod cards;
mod refusals;

use super::people::{Around, Dot, Now, people};
use super::rows::{Naming, Row, rows};
use super::words::{self, Mark};
use super::{Asking, Chat, Watch};
use crate::language::InEnglish as _;
use crate::language::Said;
use crate::language::messages::chat as says;
use crate::model::machines::MachineId;
use yori_client::chat::{DeviceKey, End, HeldBack, Refusal, WhyWaits};
use yori_client::session_chat::{
    ChatEvent, ChatStatus, DeviceNames, Entry, Failure, Happened, LetInBy, MessageNumber, NotSent, Placed, Remover,
    Restart, Standing,
};
use yori_client::{Fingerprint, Role};

const ME: DeviceKey = [1; 32];
const KAI: DeviceKey = [2; 32];
const SAM: DeviceKey = [3; 32];
const LAPTOP: DeviceKey = [4; 32];
const BOX: DeviceKey = [5; 32];
/// A day in November 2026, at noon UTC.
const NOON: u64 = 1_795_521_600_000;

fn names() -> DeviceNames {
    DeviceNames::for_tests(ME, &[(ME, "studio"), (KAI, "kai"), (SAM, "sam"), (LAPTOP, "laptop"), (BOX, "build-box")])
}

fn status(standing: Standing) -> ChatStatus {
    ChatStatus {
        standing,
        devices: vec![ME, LAPTOP, KAI, SAM],
        waiting: vec![BOX],
        held_back: vec![],
        restarted: None,
        roles: vec![
            (ME, Role::Owner),
            (LAPTOP, Role::Owner),
            (KAI, Role::Editor),
            (SAM, Role::Viewer),
            (BOX, Role::Viewer),
        ],
        unread: 0,
        adding: vec![],
    }
}

fn chat(standing: Standing) -> Chat {
    let mut chat = Chat { names: Some(names()), ..Chat::default() };
    chat.heard(ChatEvent::Status(status(standing)));
    chat
}

fn message(sender: DeviceKey, counter: u64, order: u64, text: &str) -> Entry {
    let number = MessageNumber { chat: vec![9], sender, counter };
    let what = Happened::Message { number, sent_at: NOON, text: text.into(), terminal: None };
    Entry { placed: Placed::Ordered { order, at: NOON + order * 60_000 }, what }
}

fn line(what: Happened, order: u64) -> Entry {
    Entry { placed: Placed::Ordered { order, at: NOON + order * 60_000 }, what }
}

fn shown_rows(chat: &Chat) -> Vec<Row> {
    let who = |d: &DeviceKey| Some(names().of_device(d));
    let face = |d: &DeviceKey| super::rows::Face {
        name: words::name_of(&names().of_device(d)).unwrap_or_default(),
        initials: "X".into(),
        colour: 0,
    };
    rows(chat, &Naming { who: &who, face: &face, session: "api", now: NOON + 3_600_000 })
}

/// `said` in English.
fn english(said: impl Into<Said>) -> String {
    said.into().in_english()
}

fn text_of(row: &Row) -> String {
    match row {
        Row::Day(day) => english(day.clone()),
        Row::Line { words, .. } => words.said.in_english(),
        Row::Group(g) => {
            format!(
                "{}: {}",
                g.called().in_english(),
                g.bubbles.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join(" | ")
            )
        }
    }
}

#[test]
fn messages_group_by_sender_and_the_persons_own_are_theirs() {
    let mut c = chat(Standing::Inside);
    c.heard(ChatEvent::Kept(message(KAI, 1, 2, "deploy is green")));
    c.heard(ChatEvent::Kept(message(KAI, 2, 3, "check the refresh path?")));
    c.heard(ChatEvent::Kept(message(ME, 1, 4, "on it")));
    let rows = shown_rows(&c);
    assert_eq!(
        rows.iter().map(text_of).collect::<Vec<_>>(),
        ["Today", "kai: deploy is green | check the refresh path?", "you: on it",]
    );
    let Row::Group(mine) = &rows[2] else { panic!() };
    assert!(mine.mine);
}

#[test]
fn an_entry_told_again_with_its_number_takes_the_first_ones_place() {
    let mut c = chat(Standing::Inside);
    let number = MessageNumber { chat: vec![9], sender: ME, counter: 7 };
    let maybe = Happened::MaybeNotSent { number: number.clone(), sent_at: NOON, text: "hi".into(), terminal: None };
    c.heard(ChatEvent::Kept(Entry { placed: Placed::NotOrdered { after: 1 }, what: maybe }));
    let Row::Group(g) = &shown_rows(&c)[1] else { panic!() };
    assert_eq!(g.bubbles[0].note, Some(says::maybe_not_sent()));
    c.heard(ChatEvent::Kept(message(ME, 7, 5, "hi")));
    assert_eq!(c.entries().len(), 1);
    let Row::Group(g) = &shown_rows(&c)[1] else { panic!() };
    assert_eq!(g.bubbles[0].note, None);
}

#[test]
fn not_sent_is_said_under_the_persons_own_bubble() {
    let mut c = chat(Standing::Inside);
    let number = MessageNumber { chat: vec![9], sender: ME, counter: 3 };
    let what = Happened::NotSent { number, sent_at: NOON, text: "lost".into(), terminal: None };
    c.heard(ChatEvent::Kept(Entry { placed: Placed::NotOrdered { after: 0 }, what }));
    let Row::Group(g) = &shown_rows(&c)[1] else { panic!() };
    assert!(g.mine && g.bubbles[0].warn);
    assert_eq!(g.bubbles[0].note, Some(says::not_sent()));
}

#[test]
fn joins_leaves_restarts_and_holes_are_lines_with_their_marks() {
    let mut c = chat(Standing::Inside);
    c.heard(ChatEvent::Kept(line(Happened::Joined { device: KAI, added_by: ME }, 1)));
    c.heard(ChatEvent::Kept(line(Happened::Left { device: SAM, by: Remover::Machine }, 2)));
    c.heard(ChatEvent::Kept(line(Happened::LetInAgain { by: LetInBy::Device(KAI) }, 3)));
    let hole = Entry { placed: Placed::PassedOn { by: KAI }, what: Happened::NotPassedOn { sender: SAM, missing: 2 } };
    c.heard(ChatEvent::Kept(hole));
    let rows = shown_rows(&c);
    let texts: Vec<String> = rows.iter().map(text_of).collect();
    let kai = names().of_device(&KAI).fingerprint.short();
    assert!(texts.contains(&format!("kai {kai} joined the chat")), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("sam ") && t.ends_with("left the chat: its machine took it out")));
    assert!(texts.iter().any(|t| t.starts_with("kai ") && t.ends_with("let you in again")));
    assert!(texts.iter().any(|t| t.starts_with("2 of sam ") && t.ends_with("earlier messages weren't passed on")));
    let marks: Vec<Mark> =
        rows.iter().filter_map(|r| if let Row::Line { mark, .. } = r { Some(*mark) } else { None }).collect();
    assert!(marks.contains(&Mark::Lock) && marks.contains(&Mark::Dots));
}

#[test]
fn a_restart_the_home_waits_through_is_said_and_marks_the_row_once_new() {
    let mut c = chat(Standing::Inside);
    assert_eq!(c.unread(), 0);
    let mut waiting = status(Standing::Waiting);
    waiting.restarted = Some(Restart::Waiting);
    c.heard(ChatEvent::Status(waiting));
    assert_eq!(c.unread(), 1, "a restart not seen yet");
    assert!(
        shown_rows(&c).iter().map(text_of).any(|t| t == "The chat started over: you wait to be let into the new one")
    );
    c.restart_unseen = false;
    c.heard(ChatEvent::UpToDate);
    c.heard(ChatEvent::Kept(line(Happened::Restarted { let_in_by: LetInBy::TheMachine }, 9)));
    assert_eq!(c.unread(), 1);
}

#[test]
fn the_unread_count_is_the_machines() {
    let mut c = chat(Standing::Inside);
    let mut told = status(Standing::Inside);
    told.unread = 3;
    c.heard(ChatEvent::Status(told));
    assert_eq!(c.unread(), 3);
}

#[test]
fn only_new_messages_from_another_device_are_for_a_notification() {
    let mut c = chat(Standing::Inside);
    assert_eq!(c.heard(ChatEvent::Kept(message(KAI, 1, 1, "backlog"))), None, "before it was up to date");
    c.heard(ChatEvent::UpToDate);
    assert_eq!(c.heard(ChatEvent::Kept(message(ME, 1, 2, "mine"))), None);
    assert!(c.heard(ChatEvent::Kept(message(KAI, 2, 3, "new"))).is_some());
    assert_eq!(c.newest_order(), 3);
}

fn around<'a>(here: &'a [Fingerprint], owner: bool, machine: &'a MachineId) -> Around<'a> {
    Around { machine: (machine, "studio"), here, now: NOON + 3_600_000, owner }
}

#[test]
fn people_are_the_owners_as_one_and_each_member_with_their_role() {
    let machine = MachineId::new("aaaaaaaaaaaaaaaa");
    let kai_here = [names().of_device(&KAI).fingerprint];
    let mut c = chat(Standing::Inside);
    c.heard(ChatEvent::Kept(line(Happened::Joined { device: KAI, added_by: ME }, 1)));
    let people = people(&c, &around(&kai_here, true, &machine));
    let summary: Vec<(String, Option<Role>, usize)> =
        people.iter().map(|p| (p.called().in_english(), p.role, p.devices.len())).collect();
    assert_eq!(
        summary,
        [
            ("you".into(), Some(Role::Owner), 2),
            ("kai".into(), Some(Role::Editor), 1),
            ("sam".into(), Some(Role::Viewer), 1),
            ("build-box".into(), Some(Role::Viewer), 1),
        ]
    );
    let you = &people[0];
    assert_eq!((you.devices[0].dot, &you.devices[0].now), (Dot::Here, &Now::ThisDevice));
    assert_eq!((you.devices[1].dot, &you.devices[1].now), (Dot::Away, &Now::Away));
    assert_eq!(people[1].devices[0].now, Now::Joined(yori_client::history::words::Local::of(NOON + 60_000).time()));
    assert_eq!((people[3].devices[0].dot, &people[3].devices[0].now), (Dot::Waiting, &Now::Add { asking: false }));
    let not_owner = super::people::people(&c, &around(&kai_here, false, &machine));
    assert_eq!(not_owner.iter().find(|p| p.name == "build-box").unwrap().devices[0].now, Now::Waits);
    assert_eq!(not_owner.iter().find(|p| p.role == Some(Role::Owner)).unwrap().called().in_english(), "studio");
}

#[test]
fn a_held_back_device_says_until_when_and_has_no_add() {
    let machine = MachineId::new("aaaaaaaaaaaaaaaa");
    let mut c = chat(Standing::Inside);
    let mut held = status(Standing::Inside);
    held.waiting.clear();
    held.held_back = vec![HeldBack { device: BOX, remaining: 60_000 }];
    c.heard(ChatEvent::Status(held));
    let people = people(&c, &around(&[], true, &machine));
    let device = &people.iter().find(|p| p.name == "build-box").unwrap().devices[0];
    assert_eq!(device.now, Now::HeldBack(60_000));
    assert!(words::device_now(&device.now, NOON).map(english).unwrap().starts_with("held back until "));
}

#[test]
fn a_message_sent_shows_at_once_then_goes_once_said_or_comes_back_with_why() {
    let mut c = chat(Standing::Inside);
    c.composer.type_text("hello");
    let sending = c.send().unwrap().unwrap();
    assert!(c.composer.is_blank());
    let Row::Group(g) = shown_rows(&c).last().cloned().unwrap() else { panic!() };
    assert_eq!((g.mine, g.bubbles[0].note.clone()), (true, Some(says::sending())));
    c.sent(sending.id, Ok(()));
    assert!(c.sending.is_empty());
    c.composer.type_text("again");
    let sending = c.send().unwrap().unwrap();
    c.sent(sending.id, Err(words::not_sent(&NotSent::ChatBusy).into()));
    assert_eq!(c.composer.text(), "again", "put back to try again");
    assert_eq!(c.said.clone().in_english().as_deref(), Some("The chat changed while sending: try again"));
    c.composer.take();
    c.composer.type_text(&"x".repeat(super::composer::MOST_SENT + 1));
    assert_eq!(c.send(), Err(words::too_long().into()));
}

#[test]
fn the_machine_away_says_so_and_nothing_is_written_until_it_answers() {
    let mut c = chat(Standing::Inside);
    c.heard(ChatEvent::Away);
    assert!(c.away && !c.can_write());
    assert_eq!(english(words::hint(&c, "api", "studio")), "Waits until studio answers…");
    assert_eq!(english(words::away("studio")), "studio isn't answering: new messages wait until it does.");
    c.heard(ChatEvent::Status(status(Standing::Inside)));
    assert!(!c.away && c.can_write());
}

#[test]
fn a_chat_over_says_why_and_opens_again_only_when_asked() {
    let mut c = chat(Standing::Inside);
    c.asking = Some(Asking::Drop);
    c.heard(ChatEvent::Ended(End::SessionEnded));
    assert_eq!(c.watch, Watch::Over(says::session_ended().into()));
    assert_eq!(c.asking, None);
    assert!(!c.can_write());
    let mut failed = chat(Standing::Inside);
    failed.heard(ChatEvent::Failed(Failure::Chat("bad".into())));
    assert!(matches!(failed.watch, Watch::Over(ref why) if why.in_english().contains("bad")));
    c.reopen();
    assert_eq!(c.watch, Watch::Opening);
}

#[test]
fn a_messages_http_and_https_addresses_are_its_links_and_nothing_else() {
    let mut c = chat(Standing::Inside);
    c.heard(ChatEvent::Kept(message(KAI, 1, 2, "docs at https://example.com/a. and ftp://x.example")));
    let Row::Group(g) = &shown_rows(&c)[1] else { panic!() };
    let links: Vec<&str> =
        g.bubbles[0].runs.iter().filter(|r| r.style == words::Style::Link).map(|r| r.text.as_str()).collect();
    assert_eq!(links, ["https://example.com/a"]);
    let whole: String = g.bubbles[0].runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(whole, g.bubbles[0].text, "every word kept, in order");
}

#[test]
fn items_a_later_release_kept_that_this_app_replaced_are_said_in_one_line_for_each_write_and_each_fold() {
    use yori_client::session_chat::{ChatFileKind, Replaced};
    use yori_proto::keeping::{ItemKey, NotUnderstood};
    let item = |key| NotUnderstood { list: "messages".into(), key: ItemKey::Unsigned(key), inside: Vec::new() };
    let mut c = chat(Standing::Inside);
    c.heard(ChatEvent::Replaced(Replaced::Items { file: ChatFileKind::Kept, items: vec![item(1)] }));
    c.heard(ChatEvent::Replaced(Replaced::Items { file: ChatFileKind::Chats, items: vec![item(2), item(3)] }));
    // Writes the client crate counted rather than told: one line, of
    // every item they replaced together.
    c.heard(ChatEvent::Replaced(Replaced::More { writes: 4, items: 9 }));
    c.heard(ChatEvent::Replaced(Replaced::More { writes: 1, items: 1 }));
    let lines: Vec<String> = shown_rows(&c).iter().map(text_of).collect();
    assert_eq!(
        lines,
        [
            "1 item from a newer Yori was replaced here",
            "2 items from a newer Yori were replaced here",
            "9 items from a newer Yori were replaced here",
            "1 item from a newer Yori was replaced here",
        ]
    );
}
