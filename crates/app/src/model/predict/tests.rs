//! Local echo prediction's tests.

//! Each test types into a real screen and feeds it what a program
//! echoed, recorded from that program (the terminal's own echo under
//! `/bin/sh`, a line editor's Backspace, a shell that redraws its line
//! in colour), checking what the pane draws after each step.
use super::*;
use yori_vt::Screen;

/// A pane's screen, its frame and its guesses, at a clock of the test's own.
struct Pane {
    screen: Screen,
    frame: Frame,
    p: Predictor,
    now: Instant,
}

impl Pane {
    fn new(cols: u16, rows: u16, shown: &[u8]) -> Pane {
        let mut screen = Screen::new(cols, rows).unwrap();
        screen.feed(shown);
        let mut frame = Frame::new();
        frame.update(&mut screen);
        Pane { screen, frame, p: Predictor::default(), now: Instant::now() }
    }

    /// Type `keys`, each as its own key, as the window sends them.
    fn types(&mut self, keys: &[&[u8]]) {
        for key in keys {
            self.frame.update(&mut self.screen);
            self.p.typed(Key::of(key), &self.frame, true, self.now);
        }
    }

    /// Type `text` a character at a time.
    fn types_text(&mut self, text: &str) {
        for c in text.chars() {
            let mut b = [0; 4];
            self.types(&[c.encode_utf8(&mut b).as_bytes()]);
        }
    }

    /// The program's output arrives.
    fn echo(&mut self, bytes: &[u8]) {
        self.screen.feed(bytes);
        let changed = self.frame.update(&mut self.screen);
        self.p.check(&self.frame, true, changed, self.now);
    }

    /// Type `text` and have each key echoed exactly, one after the other.
    fn types_echoed(&mut self, text: &str) {
        for c in text.chars() {
            let mut b = [0; 4];
            let key = c.encode_utf8(&mut b).as_bytes().to_vec();
            self.types(&[&key]);
            self.echo(&key);
        }
    }

    fn later(&mut self, by: Duration) {
        self.now += by;
    }
}

#[test]
fn keys_are_read_as_what_they_type() {
    assert_eq!(Key::of(b"a"), Key::Char('a'));
    assert_eq!(Key::of(b" "), Key::Char(' '));
    assert_eq!(Key::of("é".as_bytes()), Key::Char('é'));
    assert_eq!(Key::of("ж".as_bytes()), Key::Char('ж'));
    assert_eq!(Key::of(b"\x7f"), Key::Backspace);
    assert_eq!(Key::of(b"\x08"), Key::Backspace);
    assert_eq!(Key::of(b"\x1b[C"), Key::Right);
    assert_eq!(Key::of(b"\x1bOC"), Key::Right);
    // Wide, zero-width, control, several at once, other arrows, Alt, not UTF-8.
    let others: [&[u8]; 11] = [
        "日".as_bytes(),
        "\u{301}".as_bytes(),
        "😀".as_bytes(),
        b"\r",
        b"\t",
        b"\x03",
        b"ab",
        b"\x1b[D",
        b"\x1bx",
        b"\xff",
        b"",
    ];
    for other in others {
        assert_eq!(Key::of(other), Key::Other, "{other:?}");
    }
}

#[test]
fn nothing_is_drawn_until_four_keys_have_echoed_where_typed() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("ech");
    t.types_text("o");
    assert_eq!(t.p.text(), None, "three echoed so far: the fourth isn't drawn");
    t.echo(b"o");
    t.types_text(" hi");
    assert_eq!(t.p.text().as_deref(), Some(" hi"));
    assert!(t.p.take_drawn() && !t.p.take_drawn(), "drawn once, said once");
    let o = t.p.overlay();
    let cells: Vec<(u16, u16, Option<char>)> = o.cells.iter().map(|c| (c.col, c.row, c.text)).collect();
    assert_eq!(cells, [(6, 0, Some(' ')), (7, 0, Some('h')), (8, 0, Some('i'))]);
    assert_eq!(o.cursor, Some((9, 0)));
    // The screen itself is never changed by a guess.
    assert_eq!(t.screen.rows()[0], "$ echo");
    // Echoed in two pieces: each confirms what it shows.
    t.echo(b" h");
    assert_eq!(t.p.text().as_deref(), Some("i"));
    t.echo(b"i");
    assert_eq!(t.p.text(), None);
    assert!(!t.p.is_active());
    assert_eq!((t.p.confirmed, t.p.rollbacks), (7, 0));
}

#[test]
fn typed_faster_than_the_echo_comes_nothing_is_drawn_until_it_has() {
    // At a 300 ms round trip a word typed at once is all typed before
    // any of it echoes: none of it is drawn; its echoes count.
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_text("echo ");
    assert_eq!(t.p.text(), None);
    t.echo(b"echo ");
    t.types_text("typed");
    assert_eq!(t.p.text().as_deref(), Some("typed"));
}

#[test]
fn a_wrong_guess_drops_every_guess_and_four_more_must_echo() {
    // A program that echoes letters in capitals (`tr a-z A-Z`, S-051).
    let mut t = Pane::new(40, 4, b"caps\r\n");
    t.types_echoed("1234");
    t.types_text("ab");
    assert_eq!(t.p.text().as_deref(), Some("ab"));
    t.echo(b"A");
    assert_eq!(t.p.text(), None, "all of it goes");
    assert_eq!(t.p.rollbacks, 1);
    t.echo(b"B");
    t.types_text("c");
    assert_eq!(t.p.text(), None, "off until 4 more echo");
    t.echo(b"C");
    assert_eq!(t.p.rollbacks, 2, "an undrawn guess is checked too");
    t.types_echoed("5678");
    t.types_text("9");
    assert_eq!(t.p.text().as_deref(), Some("9"));
}

#[test]
fn a_shell_that_redraws_its_line_in_colour_confirms_the_guesses() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("ls -");
    t.types_text("la");
    assert_eq!(t.p.text().as_deref(), Some("la"));
    t.echo(b"\r\x1b[K$ \x1b[32mls\x1b[0m -l");
    assert_eq!(t.p.text().as_deref(), Some("a"), "the redraw got as far as `l`");
    t.echo(b"\r\x1b[K$ \x1b[32mls\x1b[0m -la");
    assert_eq!((t.p.text(), t.p.rollbacks), (None, 0));
}

#[test]
fn enter_guesses_nothing_and_what_was_guessed_before_it_stays_until_the_echo() {
    // At the bottom row: the echo of Enter scrolls the screen.
    let mut t = Pane::new(40, 2, b"one\r\n$ ");
    t.types_echoed("make");
    t.types_text(" all");
    t.types(&[b"\r"]);
    assert_eq!(t.p.text().as_deref(), Some(" all"), "still drawn: no flicker before the echo");
    // The next key, before the echo, guesses nothing.
    t.types_text("x");
    assert_eq!(t.p.text().as_deref(), Some(" all"));
    t.echo(b" all\r\nmake: done\r\n$ ");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0), "gone with the echo, quietly");
    // And the count starts again: a password prompt's keys are never drawn.
    t.echo(b"Password: ");
    t.types_text("secret");
    assert_eq!(t.p.text(), None);
    t.later(GIVE_UP);
    assert!(!t.p.expire(t.now), "nothing drawn to take away");
    assert!(!t.p.is_active());
}

#[test]
fn backspace_over_a_guess_takes_it_back_and_both_echoes_are_followed() {
    for (name, erase) in [("the terminal's own echo", &b"\x08 \x08"[..]), ("a line editor's", &b"\x08\x1b[K"[..])] {
        let mut t = Pane::new(40, 4, b"$ ");
        t.types_echoed("git ");
        t.types_text("st");
        t.types(&[b"\x7f"]);
        assert_eq!(t.p.text().as_deref(), Some("s"), "{name}");
        assert_eq!(t.p.overlay().cursor, Some((7, 0)), "{name}");
        t.types_text("a");
        assert_eq!(t.p.text().as_deref(), Some("sa"), "{name}");
        // `s`, `t`, the Backspace's erase, then `a`, in pieces.
        t.echo(b"s");
        t.echo(b"t");
        assert_eq!(t.p.text().as_deref(), Some("a"), "{name}: the `t` is drawn blank");
        assert!(t.p.overlay().cells.iter().any(|c| c.col == 7 && c.text == Some('a')), "{name}");
        t.echo(erase);
        t.echo(b"a");
        assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0), "{name}");
    }
    // All in one piece too.
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("git ");
    t.types_text("st");
    t.types(&[b"\x7f"]);
    t.types_text("a");
    t.echo(b"st\x08 \x08a");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0));
}

#[test]
fn backspace_over_what_was_really_echoed_guesses_nothing() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("abcd");
    t.types(&[b"\x7f"]);
    t.types_text("x");
    assert_eq!(t.p.text(), None, "the count starts again");
}

#[test]
fn the_cursor_moving_right_is_guessed_only_over_text() {
    let mut t = Pane::new(40, 4, b"$ abcdef\x1b[6D");
    t.types(&[b"\x1b[C", b"\x1b[C", b"\x1b[C", b"\x1b[C"]);
    t.echo(b"\x1b[4C");
    assert_eq!(t.p.confirmed, 4);
    t.types(&[b"\x1b[C"]);
    assert_eq!(t.p.overlay().cursor, Some((7, 0)), "drawn one cell on");
    assert_eq!(t.p.text(), None, "no character");
    t.echo(b"\x1b[C");
    assert!(!t.p.is_active());
    // Over the `f`, then at the end of the text, nothing to move over:
    // not guessed.
    t.types(&[b"\x1b[C"]);
    t.echo(b"\x1b[C");
    assert_eq!((t.screen.cursor(), t.p.is_active()), ((8, 0), false));
    t.types(&[b"\x1b[C"]);
    assert!(!t.p.is_active());
    // A character typed mid-line guesses nothing: a line editor inserts there.
    let mut t = Pane::new(40, 4, b"$ abcd\x1b[2D");
    t.types_text("x");
    assert!(!t.p.is_active());
}

#[test]
fn nothing_is_guessed_at_the_rows_last_cell() {
    let mut t = Pane::new(10, 4, b"$ ");
    t.types_echoed("abcdef");
    t.types_text("g");
    assert_eq!(t.p.text().as_deref(), Some("g"), "column 8 of 10");
    t.types_text("h");
    assert_eq!(t.p.text().as_deref(), Some("g"), "column 9 is the last: it would wrap");
}

#[test]
fn an_echo_that_never_comes_is_given_up_on() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("abcd");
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
    t.types_echoed("abcd");
    t.types_text("e");
    let g = t.p.generation();
    assert!(t.p.check(&t.frame, false, false, t.now), "something drawn went");
    assert_ne!(t.p.generation(), g);
    assert_eq!(t.p.text(), None);
    // And the count starts again.
    t.types_text("f");
    assert_eq!(t.p.text(), None);
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("abcd");
    assert!(!t.p.typed(Key::Char('e'), &t.frame, false, t.now));
    assert!(!t.p.is_active());
}

#[test]
fn a_held_frame_checks_nothing_until_it_is_let_go() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.screen.set_render_holds(true).unwrap();
    t.types_echoed("abcd");
    t.types_text("e");
    t.echo(b"\x1b[?2026hX");
    assert_eq!((t.p.text().as_deref(), t.p.rollbacks), (Some("e"), 0), "held: not checked");
    t.echo(b"\x08e\x1b[?2026l");
    assert_eq!((t.p.text(), t.p.rollbacks), (None, 0));
}

#[test]
fn guesses_are_bounded() {
    let mut t = Pane::new(yori_vt::MAX_COLS, 4, b"");
    t.types_echoed("abcd");
    for _ in 0..MAX_GUESSES + 10 {
        t.types_text("x");
    }
    assert_eq!(t.p.text().map(|s| s.len()), Some(MAX_GUESSES));
}

#[test]
fn a_drawn_guess_is_due_its_mark_then_its_give_up_and_nothing_else() {
    let mut t = Pane::new(40, 4, b"$ ");
    assert_eq!(t.p.next_due(t.now), None, "idle: nothing");
    t.types_echoed("abcd");
    assert_eq!(t.p.next_due(t.now), None);
    t.types_text("e");
    assert_eq!(t.p.next_due(t.now), Some(t.now + MARK_AFTER));
    t.later(MARK_AFTER);
    assert_eq!(t.p.next_due(t.now), Some(t.now - MARK_AFTER + GIVE_UP), "marked: only the give-up");
    // An undrawn guess is never marked.
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_text("a");
    assert_eq!(t.p.next_due(t.now), Some(t.now + GIVE_UP));
}

/// What a typed character's cell shows settles it: a space is pending on
/// its blank cell until the cursor passes it, then confirmed; another
/// character is pending on its blank cell before the cursor, and wrong on
/// a cell showing something else or on one the cursor has left.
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
    assert!(t.p.is_active(), "a character on its blank cell before the cursor is pending");
    t.echo(b"b");
    assert_eq!((t.p.is_active(), t.p.confirmed, t.p.rollbacks), (false, 0, 1), "another character there: wrong");

    let mut t = Pane::new(20, 2, b"$ ");
    t.types(&[b"a"]);
    t.echo(b"\r\n");
    assert_eq!((t.p.is_active(), t.p.confirmed, t.p.rollbacks), (false, 0, 1), "the cursor left its blank cell: wrong");
}
