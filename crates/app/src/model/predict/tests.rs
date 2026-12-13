//! Local echo prediction's core tests: key parsing, burst confirmation,
//! password/miss safety, timers, bounds, and slow-link throughput.

use super::*;
use yori_vt::Screen;

mod editing;
mod prompt_and_motion;

/// A pane's screen, its frame and its guesses, at a clock of the test's own.
pub(super) struct Pane {
    pub(super) screen: Screen,
    pub(super) frame: Frame,
    pub(super) p: Predictor,
    pub(super) now: Instant,
}

impl Pane {
    pub(super) fn new(cols: u16, rows: u16, shown: &[u8]) -> Pane {
        let mut screen = Screen::new(cols, rows).unwrap();
        screen.feed(shown);
        let mut frame = Frame::new();
        frame.update(&mut screen);
        let mut p = Predictor::default();
        p.feed_output(shown);
        Pane { screen, frame, p, now: Instant::now() }
    }

    /// Type `keys`, each as its own key, as the window sends them.
    pub(super) fn types(&mut self, keys: &[&[u8]]) {
        for key in keys {
            self.frame.update(&mut self.screen);
            self.p.typed(Key::of(key), &self.frame, true, self.now);
        }
    }

    /// Type `text` a character at a time.
    pub(super) fn types_text(&mut self, text: &str) {
        for c in text.chars() {
            let mut b = [0; 4];
            self.types(&[c.encode_utf8(&mut b).as_bytes()]);
        }
    }

    /// The program's output arrives.
    pub(super) fn echo(&mut self, bytes: &[u8]) {
        self.p.feed_output(bytes);
        self.screen.feed(bytes);
        let changed = self.frame.update(&mut self.screen);
        self.p.check(&self.frame, true, changed, self.now);
    }

    /// Type `text` and have each key echoed immediately, one after the other.
    pub(super) fn types_echoed(&mut self, text: &str) {
        for c in text.chars() {
            let mut b = [0; 4];
            let key = c.encode_utf8(&mut b).as_bytes().to_vec();
            self.types(&[&key]);
            self.echo(&key);
        }
    }

    pub(super) fn later(&mut self, by: Duration) {
        self.now += by;
    }
}

#[test]
fn keys_are_read_as_what_they_type_including_arrows_and_csi_u() {
    assert_eq!(Key::of(b"a"), Key::Char('a'));
    assert_eq!(Key::of(b" "), Key::Char(' '));
    assert_eq!(Key::of("é".as_bytes()), Key::Char('é'));
    assert_eq!(Key::of("ж".as_bytes()), Key::Char('ж'));
    assert_eq!(Key::of(b"\x7f"), Key::Backspace);
    assert_eq!(Key::of(b"\x08"), Key::Backspace);
    assert_eq!(Key::of(b"\x1b[C"), Key::Right);
    assert_eq!(Key::of(b"\x1bOC"), Key::Right);
    assert_eq!(Key::of(b"\x1b[1;1C"), Key::Right);
    assert_eq!(Key::of(b"\x1b[D"), Key::Left);
    assert_eq!(Key::of(b"\x1bOD"), Key::Left);
    assert_eq!(Key::of(b"\x1b[1;1D"), Key::Left);
    assert_eq!(Key::of(b"\x1b[97u"), Key::Char('a'));
    assert_eq!(Key::of(b"\x1b[97;1u"), Key::Char('a'));
    assert_eq!(Key::of(b"\x1b[97:65;2u"), Key::Char('A'));
    assert_eq!(Key::of(b"\x1b[127u"), Key::Backspace);
    assert_eq!(Key::of(b"\x1b[127;1u"), Key::Backspace);
    assert_eq!(Key::of(b"\x1b[3~"), Key::Delete);
    assert_eq!(Key::of(b"\x1b[3;1~"), Key::Delete);
    assert_eq!(Key::of(b"\x17"), Key::DeleteWord(WordKind::Space));
    assert_eq!(Key::of(b"\x1b\x7f"), Key::DeleteWord(WordKind::Alnum));
    assert_eq!(Key::of(b"\x1b[127;3u"), Key::DeleteWord(WordKind::Alnum));
    assert_eq!(Key::of(b"\x15"), Key::DeleteToLineStart);
    assert_eq!(Key::of(b"\x0b"), Key::DeleteToLineEnd);
    assert_eq!(Key::of(b"\x01"), Key::LineStart);
    assert_eq!(Key::of(b"\x1b[H"), Key::LineStart);
    assert_eq!(Key::of(b"\x1b[97;5u"), Key::LineStart);
    assert_eq!(Key::of(b"\x05"), Key::LineEnd);
    assert_eq!(Key::of(b"\x1b[F"), Key::LineEnd);
    assert_eq!(Key::of(b"\x1bb"), Key::WordLeft);
    assert_eq!(Key::of(b"\x1b[1;3D"), Key::WordLeft);
    assert_eq!(Key::of(b"\x1b[1;5D"), Key::WordLeft);
    assert_eq!(Key::of(b"\x1bf"), Key::WordRight);
    assert_eq!(Key::of(b"\x1b[1;3C"), Key::WordRight);
    assert_eq!(Key::of(b"\x1b[1;5C"), Key::WordRight);
    let others: [&[u8]; 13] = [
        "日".as_bytes(),
        "\u{301}".as_bytes(),
        "😀".as_bytes(),
        b"\r",
        b"\t",
        b"\x03",
        b"ab",
        b"\x1b[A",
        b"\x1bx",
        b"\x1b[99;5u",
        b"\x1b[97;1:3u",
        b"\xff",
        b"",
    ];
    for other in others {
        assert_eq!(Key::of(other), Key::Other, "{other:?}");
    }
}

#[test]
fn a_burst_is_drawn_once_one_key_echoes_including_keys_typed_before_it() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_text("echo hi");
    assert_eq!(t.p.text(), None, "undrawn until one key echoes");
    assert!(!t.p.shows());
    t.echo(b"e");
    assert_eq!(t.p.text().as_deref(), Some("cho hi"));
    assert!(t.p.shows());
    t.types_text("!");
    assert_eq!(t.p.text().as_deref(), Some("cho hi!"));
    assert!(t.p.take_drawn() && !t.p.take_drawn(), "drawn once, said once");
    assert_eq!(t.screen.rows()[0], "$ e", "screen itself is never mutated");
    t.echo(b"cho hi!");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.confirmed, t.p.rollbacks), (None, false, 8, 0));
}

#[test]
fn a_wrong_guess_locks_until_non_predicted_key_and_frame_advance_and_undrawn_misses_are_quiet() {
    // Program echoing `*` for a password (even if the password itself contains `*`).
    let mut t = Pane::new(40, 4, b"Password: ");
    t.types_text("p*ss");
    assert_eq!(t.p.text(), None);
    t.echo(b"*");
    assert_eq!(t.p.rollbacks, 0, "undrawn miss is quiet");
    t.types_text("*abc");
    t.echo(b"****");
    assert_eq!(t.p.text(), None, "locked against *-password confirmation");
    assert_eq!(t.p.rollbacks, 0);
    t.types(&[b"\r"]);
    t.echo(b"\r\n$ ");
    t.types_text("ls");
    t.echo(b"l");
    assert_eq!(t.p.text().as_deref(), Some("s"));

    // Program echoing uppercase (`tr a-z A-Z`, S-051): drawn miss rolls back and locks.
    let mut t = Pane::new(40, 4, b"caps\r\n");
    t.types_echoed("1");
    t.types_text("ab");
    assert_eq!(t.p.text().as_deref(), Some("ab"));
    t.echo(b"A");
    assert_eq!((t.p.text(), t.p.rollbacks), (None, 1));
    t.echo(b"B");
    t.types_text("cd");
    assert_eq!(t.p.text(), None, "locked after miss");
    t.echo(b"CD");
    assert_eq!(t.p.rollbacks, 1, "nothing guessed while locked");
}

#[test]
fn cursor_movement_by_program_starts_a_new_unconfirmed_burst() {
    let mut t = Pane::new(40, 4, b"Continue? ");
    t.types_echoed("y");
    t.echo(b"\r\nPassword: ");
    t.types_text("secret");
    assert_eq!(t.p.text(), None, "cursor moved to prompt: new unconfirmed burst");
    t.later(GIVE_UP);
    assert!(!t.p.expire(t.now), "nothing drawn to take away");
    assert_eq!(t.p.rollbacks, 0);
}

#[test]
fn slow_link_burst_timeline_draws_most_keys_before_their_echo() {
    // 5 command lines of 10 chars (50 total), 250 ms RTT, 60 ms between keys.
    // Count every key that appears in the prediction overlay before its own echo arrives
    // (old 4-echo rule drew 18 of 50; burst prediction draws 45 of 50).
    let mut t = Pane::new(80, 10, b"$ ");
    let rtt = Duration::from_millis(250);
    let pace = Duration::from_millis(60);
    let mut drawn_before_echo = 0usize;
    for line in ["echo alpha", "git status", "cargo test", "ls -la src", "make check"] {
        let mut inflight: VecDeque<(Instant, Vec<u8>)> = VecDeque::new();
        let mut seen_cols = std::collections::BTreeSet::new();
        let mut record_drawn = |p: &Predictor, frame: &Frame| {
            for cell in p.overlay(frame).cells {
                if cell.text.is_some() {
                    seen_cols.insert((cell.col, cell.row));
                }
            }
        };
        for ch in line.chars() {
            while inflight.front().is_some_and(|(at, _)| *at <= t.now) {
                let (_, bytes) = inflight.pop_front().unwrap();
                t.echo(&bytes);
                record_drawn(&t.p, &t.frame);
            }
            let mut b = [0; 4];
            let bytes = ch.encode_utf8(&mut b).as_bytes().to_vec();
            t.types(&[&bytes]);
            record_drawn(&t.p, &t.frame);
            inflight.push_back((t.now + rtt, bytes));
            t.later(pace);
        }
        for (at, bytes) in inflight {
            t.now = t.now.max(at);
            t.echo(&bytes);
            record_drawn(&t.p, &t.frame);
        }
        drawn_before_echo += seen_cols.len();
        t.types(&[b"\r"]);
        t.later(rtt);
        t.echo(b"\r\n$ ");
    }
    assert_eq!(drawn_before_echo, 45, "every key after each line's first echo (45/50) draws before its own echo");
    assert_eq!(t.p.rollbacks, 0);
}

#[test]
fn an_echo_that_never_comes_is_given_up_on() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("a");
    t.types_text("e");
    t.later(GIVE_UP - Duration::from_millis(1));
    assert!(!t.p.expire(t.now));
    t.later(Duration::from_millis(1));
    assert!(t.p.expire(t.now), "taken away");
    assert_eq!((t.p.text(), t.p.rollbacks, t.p.next_due(t.now)), (None, 1, None));
}

#[test]
fn when_the_pane_may_not_predict_every_guess_goes() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("a");
    t.types_text("e");
    let g = t.p.generation();
    assert!(t.p.check(&t.frame, false, false, t.now), "something drawn went");
    assert_ne!(t.p.generation(), g);
    assert_eq!(t.p.text(), None);
    t.types_text("f");
    assert_eq!(t.p.text(), None);
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("a");
    assert!(!t.p.typed(Key::Char('e'), &t.frame, false, t.now));
    assert!(!t.p.is_active());
}

#[test]
fn guesses_are_bounded() {
    let mut t = Pane::new(yori_vt::MAX_COLS, 4, b"");
    t.types_echoed("a");
    for _ in 0..MAX_GUESSES + 10 {
        t.types_text("x");
    }
    assert_eq!(t.p.text().map(|s| s.len()), Some(MAX_GUESSES));
}

#[test]
fn a_drawn_guess_is_due_its_mark_then_its_give_up_and_nothing_else() {
    let mut t = Pane::new(40, 4, b"$ ");
    assert_eq!(t.p.next_due(t.now), None, "idle: nothing");
    t.types_echoed("a");
    assert_eq!(t.p.next_due(t.now), None);
    t.types_text("e");
    assert_eq!(t.p.next_due(t.now), Some(t.now + MARK_AFTER));
    t.later(MARK_AFTER);
    assert_eq!(t.p.next_due(t.now), Some(t.now - MARK_AFTER + GIVE_UP), "marked: only the give-up");
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_text("a");
    assert_eq!(t.p.next_due(t.now), Some(t.now + GIVE_UP));
}

#[test]
fn a_typed_characters_cell_settles_it() {
    let mut t = Pane::new(20, 2, b"$ ");
    t.types(&[b" "]);
    t.echo(b"");
    assert!(t.p.is_active(), "a space on its blank cell before the cursor is pending");
    t.echo(b" ");
    assert_eq!((t.p.is_active(), t.p.confirmed, t.p.rollbacks), (false, 1, 0), "the cursor passed it: confirmed");

    let mut t = Pane::new(20, 2, b"$ ");
    t.types(&[b"a"]);
    t.echo(b"");
    assert!(t.p.is_active());
    t.echo(b"b");
    assert_eq!((t.p.is_active(), t.p.confirmed, t.p.rollbacks), (false, 0, 0), "undrawn miss goes quietly");

    let mut t = Pane::new(20, 2, b"$ ");
    t.types_echoed("x");
    t.types(&[b"a"]);
    t.echo(b"\r\n");
    assert_eq!((t.p.is_active(), t.p.confirmed, t.p.rollbacks), (false, 1, 1), "drawn miss counts rollback");
}
