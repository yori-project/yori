//! The history tab's tests.

use super::*;
use crate::model::layout::PaneId;
use yori_client::{ControlHow, ControlMove, Role, TerminalId};

fn fp(n: u64) -> Fingerprint {
    Fingerprint::parse(&format!("{n:016x}")).unwrap()
}

fn kai() -> Person {
    Person { name: "kai".into(), fingerprint: Some(fp(13)), is_you: false }
}

fn laptop() -> Person {
    Person { name: "laptop".into(), fingerprint: Some(fp(7)), is_you: true }
}

/// 2026-11-11 05:02:07 UTC, and `n` minutes on.
fn at(minutes: u64) -> u64 {
    1_794_373_327_000 + minutes * 60_000
}

fn joined(n: u64, minutes: u64) -> HistoryEntry {
    HistoryEntry { number: n, at: at(minutes), what: Happened::Joined { who: kai(), role: Role::Editor, invite: None } }
}

fn view() -> View {
    View::new(MachineId::of(&fp(3)), "studio".into(), SessionId::new("#1"), "api".into(), TabId(1))
}

fn page(range: std::ops::RangeInclusive<u64>, more: bool) -> HistoryPage {
    HistoryPage { entries: range.map(|n| joined(n, n)).collect(), more }
}

fn numbers(v: &View) -> Vec<u64> {
    v.newest_first().iter().map(|e| e.number).collect()
}

fn asked(e: &HistoryEffect) -> (u64, Option<u64>) {
    match e {
        HistoryEffect::Read { ask, before, .. } => (*ask, *before),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_newest_page_then_show_earlier_reads_the_page_before_the_oldest_shown() {
    let mut v = view();
    let pane = PaneId(4);
    let (ask, before) = asked(&v.read_newest(pane));
    assert_eq!(before, None);
    assert!(v.loading() && v.read_earlier(pane).is_none(), "one read at a time");
    v.on_read(ask, Ok(page(301..=500, true)));
    assert!(!v.loading() && v.more && v.read);
    assert_eq!(numbers(&v).len(), PAGE as usize);
    assert_eq!(numbers(&v)[0], 500, "newest first");
    let (ask, before) = asked(&v.read_earlier(pane).expect("more kept"));
    assert_eq!(before, Some(301), "before the oldest shown");
    v.on_read(ask, Ok(page(101..=300, true)));
    assert_eq!(numbers(&v).len(), 400);
    let (ask, _) = asked(&v.read_earlier(pane).unwrap());
    v.on_read(ask, Ok(page(1..=100, false)));
    assert_eq!(*numbers(&v).last().unwrap(), 1);
    assert!(!v.more && v.read_earlier(pane).is_none(), "nothing older is kept");
}

#[test]
fn a_read_overtaken_is_let_go_and_read_again_keeps_what_came_as_news_after_it() {
    let mut v = view();
    let pane = PaneId(4);
    let (first, _) = asked(&v.read_newest(pane));
    v.on_read(first, Ok(page(1..=10, false)));
    // Heard again after a reconnect: read the newest again; news that
    // comes meanwhile stays, and the answer to the overtaken read is
    // let go.
    let (earlier, _) = asked(&v.read_newest(pane));
    let (again, _) = asked(&v.read_newest(pane));
    assert!(v.on_entry(&SessionId::new("#1"), joined(13, 13)));
    v.on_read(earlier, Ok(page(1..=3, false)));
    assert_eq!(numbers(&v).len(), 11, "the overtaken answer changed nothing");
    v.on_read(again, Ok(page(5..=12, true)));
    assert_eq!(numbers(&v), [13, 12, 11, 10, 9, 8, 7, 6, 5], "the read's, and the news after it");
    assert!(v.more);
}

#[test]
fn a_live_entry_shows_at_the_top_for_its_own_session_only_and_once() {
    let mut v = view();
    let (ask, _) = asked(&v.read_newest(PaneId(4)));
    v.on_read(ask, Ok(page(1..=2, false)));
    assert!(!v.on_entry(&SessionId::new("#2"), joined(3, 3)), "another session's");
    assert_eq!(numbers(&v), [2, 1]);
    assert!(v.on_entry(&SessionId::new("#1"), joined(3, 3)));
    assert!(!v.on_entry(&SessionId::new("#1"), joined(3, 3)), "the same entry once");
    assert_eq!(numbers(&v), [3, 2, 1]);
    assert_eq!(v.lines()[0].text, "kai joined as an editor");
    // A typing entry heard again with a higher count is shown in its
    // place.
    let typed = |times| HistoryEntry {
        number: 4,
        at: at(4),
        what: Happened::TypedInto {
            terminal: TerminalId::new("#2"),
            address: "api/2".into(),
            by: kai(),
            from: Some(TerminalId::new("#1")),
            from_address: Some("api/1".into()),
            times,
            last: at(4),
        },
    };
    v.scroll = 2;
    assert!(v.on_entry(&SessionId::new("#1"), typed(1)));
    assert_eq!(v.scroll, 3, "a new entry moves the rows below it");
    assert!(v.on_entry(&SessionId::new("#1"), typed(12)), "its count grew");
    assert!(!v.on_entry(&SessionId::new("#1"), typed(12)), "the same again");
    assert_eq!(v.scroll, 3, "an entry in its place moves nothing");
    assert_eq!(numbers(&v), [4, 3, 2, 1]);
    assert_eq!(v.lines()[0].text, "api/1 (kai) typed into api/2 (12 times)");
}

#[test]
fn entries_are_grouped_by_day_newest_first_and_the_dropped_note_comes_last() {
    let mut v = view();
    let day = 24 * 60;
    let entries = vec![
        HistoryEntry { number: 1, at: at(0), what: Happened::Dropped { entries: 1000 } },
        joined(2, 1),
        HistoryEntry {
            number: 3,
            at: at(day + 2),
            what: Happened::Control {
                terminal: TerminalId::new("t1"),
                address: "api/1".into(),
                moved: ControlMove { from: Some(laptop()), to: Some(kai()), how: ControlHow::Took },
            },
        },
        joined(4, day + 3),
    ];
    let (ask, _) = asked(&v.read_newest(PaneId(4)));
    v.on_read(ask, Ok(HistoryPage { entries, more: false }));
    let lines = v.lines();
    let rows = View::rows(&lines);
    let thursday = words::Local::of(at(day)).day_heading();
    let wednesday = words::Local::of(at(0)).day_heading();
    assert_ne!(thursday, wednesday);
    assert_eq!(
        rows,
        [Row::Day(thursday), Row::Entry(0), Row::Entry(1), Row::Day(wednesday), Row::Entry(2), Row::Dropped(3)]
    );
    assert_eq!(lines[1].text, "kai took control of api/1 from laptop");
    let names: Vec<&str> = lines[1].people.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["kai", "laptop"], "the one who did it first");
    assert_eq!(lines[1].people[0].initials, "K");
    assert_eq!(lines[3].text, "earlier history was dropped (1,000 entries)");
    assert_eq!(capitalised(&lines[3].text), "Earlier history was dropped (1,000 entries)");
    assert!(lines[3].people.is_empty());
}

#[test]
fn an_empty_history_says_so_and_a_refusal_or_an_older_daemon_says_why() {
    let mut v = view();
    assert_eq!(v.said(), None, "nothing said before the read");
    let (ask, _) = asked(&v.read_newest(PaneId(4)));
    v.on_read(ask, Ok(HistoryPage::default()));
    assert!(v.said().unwrap().starts_with("Nothing is recorded in api's history yet"));
    let (ask, _) = asked(&v.read_newest(PaneId(4)));
    v.on_read(ask, Err(Unread::Older));
    assert_eq!(v.said().unwrap(), "studio's yori is older: it keeps no session history");
    let (ask, _) = asked(&v.read_newest(PaneId(4)));
    v.on_read(ask, Err(Unread::Said("no session \"api\"".into())));
    assert_eq!(v.said().unwrap(), "no session \"api\"");
}

#[test]
fn the_machines_own_socket_is_the_machines_key_and_shared_initials_take_two_letters() {
    let mut v = view();
    let bob = Person { name: "kate".into(), fingerprint: None, is_you: true };
    let entries = vec![
        HistoryEntry { number: 1, at: at(0), what: Happened::Joined { who: bob, role: Role::Owner, invite: None } },
        joined(2, 1),
    ];
    let (ask, _) = asked(&v.read_newest(PaneId(4)));
    v.on_read(ask, Ok(HistoryPage { entries, more: false }));
    let lines = v.lines();
    assert_eq!(lines[1].people[0].key, Some(fp(3)), "studio's own key");
    assert_eq!((lines[0].people[0].initials.as_str(), lines[1].people[0].initials.as_str()), ("KA", "KA"));
}
