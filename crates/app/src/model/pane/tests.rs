use super::super::settings::CursorStyle;
use super::*;
use crate::language::InEnglish as _;
use bytes::Bytes;
use yori_client::Event;
use yori_vt::{CursorShape, DefaultColors};

fn member(name: &str, is_you: bool) -> Member {
    let id = yori_client::MemberId::for_tests(if is_you { 1 } else { 2 });
    Member {
        id,
        name: name.into(),
        fingerprint: None,
        role: yori_client::Role::Owner,
        is_you,
        counted_as: None,
        this_connection: false,
    }
}

fn you() -> Member {
    member("me", true)
}

#[test]
fn a_redraw_fills_a_fresh_screen_at_the_terminals_size() {
    let mut pane = Pane::new(PaneId(1), Size::new(40, 10));
    pane.apply(Event::Size { cols: 30, rows: 5 });
    pane.apply(Event::Redraw(Bytes::from_static(b"hello")));
    assert_eq!(pane.status, Status::Live);
    assert_eq!(pane.screen.size(), (30, 5));
    assert_eq!(pane.screen.rows()[0], "hello");
    pane.apply(Event::Output(Bytes::from_static(b"\x1b]2;make\x07 world")));
    assert_eq!(pane.screen.rows()[0], "hello world");
    // The title shown is the daemon's, from the listing (Workspace::on_sessions).
    assert_eq!(pane.shown_title().in_english(), "terminal");
}

#[test]
fn history_before_the_first_redraw_becomes_the_scrollback() {
    let mut pane = Pane::new(PaneId(1), Size::new(40, 10));
    pane.apply(Event::Size { cols: 20, rows: 3 });
    // In pieces, split anywhere.
    assert!(!pane.apply(Event::History(Bytes::from_static(b"\x1b[1mone\x1b[0m\r\ntw"))));
    pane.apply(Event::History(Bytes::from_static(b"o\r\nthree\r\nfour")));
    pane.apply(Event::Redraw(Bytes::from_static(b"\x1b[H\x1b[2J$ ")));
    assert_eq!(pane.status, Status::Live);
    assert_eq!(pane.screen.scrollback(), ["one", "two", "three", "four"]);
    assert_eq!(pane.screen.rows()[0], "$");
    // History after a redraw (there shouldn't be) changes nothing.
    pane.apply(Event::History(Bytes::from_static(b"stray")));
    assert_eq!(pane.screen.scrollback(), ["one", "two", "three", "four"]);
    assert_eq!(pane.screen.rows()[0], "$");
}

#[test]
fn a_reconnect_keeps_the_scrollback_and_leaves_the_alternate_screen() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    pane.apply(Event::Size { cols: 20, rows: 3 });
    pane.apply(Event::Redraw(Bytes::from_static(b"one\r\ntwo\r\nthree\r\nfour\r\n\x1b[?1049hvim")));
    assert!(pane.screen.alternate_screen());
    assert_eq!(pane.counts.attachments, 1);
    pane.apply(Event::Reconnecting);
    assert_eq!(pane.status, Status::Reconnecting);
    pane.apply(Event::Size { cols: 20, rows: 3 });
    pane.apply(Event::Redraw(Bytes::from_static(b"\x1b[H\x1b[2Jback")));
    assert!(!pane.screen.alternate_screen());
    assert_eq!(pane.counts.attachments, 2);
    assert!(pane.screen.scrollback().contains(&"one".to_string()), "{:?}", pane.screen.scrollback());
    assert_eq!(pane.status, Status::Live);
}

#[test]
fn a_refused_reattach_and_a_closed_attachment_say_so() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    pane.apply(Event::Redraw(Bytes::from_static(b"x")));
    pane.apply(Event::Reconnecting);
    pane.apply(Event::Error("no terminal called pair/1".into()));
    assert_eq!(pane.status.note().in_english().as_deref(), Some("couldn't attach again: no terminal called pair/1"));
    assert!(!pane.status.takes_keys());
    let mut pane = Pane::new(PaneId(2), Size::new(20, 3));
    pane.apply(Event::Redraw(Bytes::from_static(b"x")));
    pane.apply(Event::Error("refused".into()));
    assert_eq!(pane.status, Status::Live, "an error while live is only said");
    pane.apply(Event::Detached(None));
    assert_eq!(pane.status.as_str(), "detached");
    assert!(!pane.status.takes_keys());
    // Taken away by the daemon, it says why.
    pane.apply(Event::Detached(Some("your access to pair was removed".into())));
    assert_eq!(pane.status.note().in_english().as_deref(), Some("detached: your access to pair was removed"));
}

#[test]
fn a_full_queue_while_its_machine_isnt_answering_says_keys_not_sent() {
    let busy = yori_client::Error::Busy.to_string();
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    pane.apply(Event::Redraw(Bytes::from_static(b"x")));
    pane.machine_note = Some("build isn't answering".into());
    assert_eq!(pane.note().in_english().as_deref(), Some("build isn't answering"));
    pane.apply(Event::Error(busy.clone()));
    assert_eq!(pane.error, Some(InputError::KeysNotSent));
    assert_eq!(pane.note().in_english().as_deref(), Some("not connected: keys not sent"));
    // Answering, a full queue is said as it is.
    let mut pane = Pane::new(PaneId(2), Size::new(20, 3));
    pane.apply(Event::Redraw(Bytes::from_static(b"x")));
    pane.apply(Event::Error(busy.clone()));
    assert_eq!(pane.error, Some(InputError::Said(Said::AsSent(busy))));
}

#[test]
fn exiting_keeps_the_last_screen_and_says_the_code() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    pane.apply(Event::Redraw(Bytes::from_static(b"last words")));
    pane.apply(Event::Exited(Some(3)));
    assert_eq!(pane.status.note().in_english().as_deref(), Some("exited with code 3"));
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.seen().drawn_rows()[0], "last words");
    assert!(!pane.status.takes_keys());
}

#[test]
fn only_a_driving_pane_sends_its_size() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    pane.apply(Event::Redraw(Bytes::new()));
    assert_eq!(pane.set_cells(Size::new(30, 4)), None);
    pane.presence.driver = Some(you());
    assert_eq!(pane.set_cells(Size::new(30, 4)), Some(Size::new(30, 4)));
    assert_eq!(pane.screen.size(), (30, 4));
    assert_eq!(pane.set_cells(Size::new(30, 4)), None);
}

#[test]
fn while_driving_an_earlier_size_confirmed_late_doesnt_shrink_the_screen_back() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    pane.apply(Event::Redraw(Bytes::new()));
    pane.presence.driver = Some(you());
    assert_eq!(pane.set_cells(Size::new(30, 4)), Some(Size::new(30, 4)));
    assert_eq!(pane.set_cells(Size::new(34, 4)), Some(Size::new(34, 4)));
    // The daemon's word on the first resize arrives after the second.
    pane.apply(Event::Size { cols: 30, rows: 4 });
    assert_eq!(pane.screen.size(), (34, 4));
    pane.apply(Event::Size { cols: 34, rows: 4 });
    assert_eq!(pane.terminal_size, Size::new(34, 4));
    // Someone else drives: their size is the terminal's.
    pane.presence.driver = Some(member("alice", false));
    pane.apply(Event::Size { cols: 80, rows: 24 });
    assert_eq!(pane.screen.size(), (80, 24));
}

#[test]
fn a_watcher_of_a_bigger_screen_is_cropped_following_the_cursor() {
    let mut pane = Pane::new(PaneId(1), Size::new(10, 2));
    pane.presence.driver = Some(member("alice", false));
    pane.apply(Event::Size { cols: 20, rows: 4 });
    pane.apply(Event::Redraw(Bytes::from_static(b"a\r\nb\r\nc\r\n0123456789abcde")));
    assert!(pane.seen().is_cropped());
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.seen().drawn_rows(), vec![String::new(), "6789abcde".to_string()]);
}

#[test]
fn every_screen_a_pane_makes_has_the_themes_colours_and_follows_holds() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    let bg = yori_vt::Rgb::new(0x11, 0x14, 0x19);
    // Both defaults: libghostty-vt reports the background as black
    // while no default foreground is set (the theme always sets both).
    let setup = ScreenSetup {
        colors: DefaultColors {
            foreground: Some(yori_vt::Rgb::new(0xC9, 0xCE, 0xD6)),
            background: Some(bg),
            ..DefaultColors::default()
        },
        cursor: Some((CursorStyle::Bar, false)),
        clipboard_writes: true,
        answers: None,
    };
    pane.set_setup(&setup);
    // The first redraw starts a fresh screen: it is set up too.
    pane.apply(Event::Redraw(Bytes::from_static(b"\x1b[?2026hheld")));
    assert!(pane.screen.render_hold().is_some(), "synchronized output is followed");
    pane.screen.end_render_hold();
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.frame.colors.background, bg);
    assert_eq!(pane.frame.cursor.shape, yori_vt::CursorShape::Bar);
    assert!(!pane.frame.cursor.blinking);
}

#[test]
fn with_the_bar_setting_a_programs_cursor_reset_gives_the_bar_and_its_own_shape_stays() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    let bar = ScreenSetup { cursor: Some((CursorStyle::Bar, true)), ..ScreenSetup::default() };
    pane.set_setup(&bar);
    pane.apply(Event::Redraw(Bytes::from_static(b"$ vim")));
    // vim sets a block, then resets on leaving (`CSI 0 q`).
    pane.apply(Event::Output(Bytes::from_static(b"\x1b[2 q")));
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.frame.cursor.shape, CursorShape::Block);
    // A new look (a theme or setting change) leaves the program's shape.
    let underline = ScreenSetup { cursor: Some((CursorStyle::Underline, false)), ..ScreenSetup::default() };
    pane.set_setup(&underline);
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.frame.cursor.shape, CursorShape::Block);
    pane.set_setup(&bar);
    pane.apply(Event::Output(Bytes::from_static(b"\x1b[0 q")));
    pane.frame.update(&mut pane.screen);
    assert_eq!((pane.frame.cursor.shape, pane.frame.cursor.blinking), (CursorShape::Bar, true));
}

#[test]
fn a_pane_scrolls_its_own_view_and_output_doesnt_move_it() {
    let mut pane = Pane::new(PaneId(1), Size::new(20, 3));
    let lines: String = (0..20).map(|i| format!("line {i}\r\n")).collect();
    pane.apply(Event::Redraw(Bytes::from(lines)));
    pane.scroll(-5);
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.seen().drawn_rows()[0], "line 13");
    pane.apply(Event::Output(Bytes::from_static(b"more\r\n")));
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.seen().drawn_rows()[0], "line 13", "output doesn't jump the view back");
    pane.scroll_to_bottom();
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.seen().drawn_rows(), ["line 19", "more", ""]);
}

#[test]
fn a_pane_bar_notes_how_its_terminal_is_unless_it_runs() {
    let cases = [
        (Status::Starting, None),
        (Status::Attaching, None),
        (Status::Live, None),
        (Status::Reconnecting, Some("reconnecting…")),
        (Status::Unreachable, Some("unreachable")),
        (Status::Exited(Some(2)), Some("exited with code 2")),
        (Status::Exited(None), Some("exited")),
        (Status::Lost, Some("lost")),
        (Status::LostKept, Some("lost (kept): comes back when the daemon next starts")),
        (Status::Detached(None), Some("detached: its terminal keeps running")),
        (Status::Detached(Some("its session was left".into())), Some("detached: its session was left")),
        (Status::EndedWhileClosed, Some("ended while Yori was closed")),
        (Status::Failed("no such folder".into()), Some("no such folder")),
        (Status::Waiting("build isn't answering".into()), Some("build isn't answering")),
    ];
    for (status, note) in cases {
        assert_eq!(status.note().in_english().as_deref(), note, "{status:?}");
    }
}

#[test]
fn state_says_each_status_in_its_own_word() {
    let cases = [
        (Status::Starting, "starting"),
        (Status::Attaching, "attaching"),
        (Status::Live, "running"),
        (Status::Reconnecting, "reconnecting"),
        (Status::Unreachable, "unreachable"),
        (Status::Waiting("build isn't answering".into()), "waiting"),
        (Status::Exited(Some(1)), "exited"),
        (Status::Lost, "lost"),
        (Status::LostKept, "lost (kept)"),
        (Status::Detached(None), "detached"),
        (Status::EndedWhileClosed, "ended"),
        (Status::Failed("no such folder".into()), "failed"),
    ];
    for (status, word) in cases {
        assert_eq!(status.as_str(), word, "{status:?}");
    }
}
