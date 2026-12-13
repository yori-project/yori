//! Line editing, shell redraws, Backspace, arrows, right prompts, TUI borders,
//! faint autosuggestions, wrapping, and synchronized output holds.

use super::super::*;
use super::Pane;

#[test]
fn a_shell_that_redraws_its_line_in_colour_confirms_the_guesses() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("l");
    t.types_text("s -la");
    assert_eq!(t.p.text().as_deref(), Some("s -la"));
    t.echo(b"\r\x1b[K$ \x1b[32mls\x1b[0m -l");
    assert_eq!(t.p.text().as_deref(), Some("a"), "the redraw got as far as `l`");
    t.echo(b"\r\x1b[K$ \x1b[32mls\x1b[0m -la");
    assert_eq!((t.p.text(), t.p.rollbacks), (None, 0));
}

#[test]
fn enter_guesses_nothing_and_what_was_guessed_before_it_stays_until_the_echo() {
    let mut t = Pane::new(40, 2, b"one\r\n$ ");
    t.types_echoed("m");
    t.types_text("ake all");
    t.types(&[b"\r"]);
    assert_eq!(t.p.text().as_deref(), Some("ake all"), "still drawn: no flicker before the echo");
    t.types_text("x");
    assert_eq!(t.p.text().as_deref(), Some("ake all"));
    t.echo(b"ake all\r\nmake: done\r\n$ ");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0));
    t.echo(b"Password: ");
    t.types_text("secret");
    assert_eq!(t.p.text(), None);
    t.later(GIVE_UP);
    assert!(!t.p.expire(t.now));
    assert_eq!(t.p.rollbacks, 0);
}

#[test]
fn backspace_over_unconfirmed_guess_drawn_or_undrawn_takes_it_back() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_text("gt");
    t.types(&[b"\x7f"]);
    t.types_text("it");
    assert_eq!(t.p.text(), None);
    t.echo(b"g");
    assert_eq!(t.p.text().as_deref(), Some("it"), "burst confirmed with typo already erased");
    t.echo(b"t\x08 \x08it");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0));

    for (name, erase) in [("kernel echo", &b"\x08 \x08"[..]), ("line editor", &b"\x08\x1b[K"[..])] {
        let mut t = Pane::new(40, 4, b"$ ");
        t.types_echoed("g");
        t.types_text("it st");
        t.types(&[b"\x7f"]);
        assert_eq!(t.p.text().as_deref(), Some("it s"), "{name}");
        t.types_text("a");
        assert_eq!(t.p.text().as_deref(), Some("it sa"), "{name}");
        t.echo(b"it st");
        t.echo(erase);
        t.echo(b"a");
        assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0), "{name}");
    }
}

#[test]
fn backspace_over_already_confirmed_text_erases_back_to_burst_origin_and_keeps_burst_alive() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("hello");
    assert_eq!(t.screen.cursor(), (7, 0));
    t.types(&[b"\x7f", b"\x7f"]);
    let o = t.p.overlay(&t.frame);
    assert_eq!(o.cursor, Some((5, 0)), "cursor steps back two cells");
    assert_eq!(o.cells.len(), 2);
    assert_eq!((o.cells[0].col, o.cells[0].text), (5, None));
    assert_eq!((o.cells[1].col, o.cells[1].text), (6, None));
    t.types_text("p");
    assert_eq!(t.p.text().as_deref(), Some("p"), "burst stayed alive after confirmed Backspace");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((6, 0)));
    t.echo(b"\x08 \x08");
    assert_eq!(t.p.text().as_deref(), Some("p"));
    t.echo(b"\x08 \x08p");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0));

    // Never erases past the burst origin (into the `$ ` prompt).
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("a");
    t.types(&[b"\x7f"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((2, 0)));
    t.types(&[b"\x7f"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((2, 0)));
}

#[test]
fn left_and_right_arrows_move_cursor_over_text_and_keep_burst_alive() {
    let mut t = Pane::new(40, 4, b"$ abcdef");
    t.types(&[b"\x1b[D"]);
    t.echo(b"\x1b[D");
    assert_eq!(t.p.confirmed, 1);
    t.types(&[b"\x1b[D", b"\x1b[D"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((5, 0)), "drawn two cells left");
    t.echo(b"\x1b[2D");
    assert!(!t.p.is_active());
    t.types(&[b"\x1b[C", b"\x1b[C"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((7, 0)), "drawn two cells right");
    t.echo(b"\x1b[2C");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn typing_works_with_right_prompt_and_tui_box_borders() {
    let mut t = Pane::new(30, 4, b"$ \x1b[1;27Hmain\x1b[1;3H");
    t.types_echoed("g");
    t.types_text("it status");
    assert_eq!(t.p.text().as_deref(), Some("it status"));
    t.echo(b"it status");
    assert_eq!((t.p.text(), t.p.rollbacks), (None, 0));

    let mut t = Pane::new(20, 4, b"| \x1b[1;16H|\x1b[1;3H");
    t.types_echoed("a");
    t.types_text("bcdefghijkl");
    assert_eq!(t.p.text().as_deref(), Some("bcdefghijkl"));
    t.types_text("m");
    assert_eq!(t.p.text().as_deref(), Some("bcdefghijkl"));
}

#[test]
fn typing_works_over_faint_autosuggestion_ghost_text() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.types_echoed("g");
    t.echo(b"\x1b[2mit status\x1b[0m\x1b[9D");
    assert_eq!(t.screen.cursor(), (3, 0));
    t.types_text("ix");
    assert_eq!(t.p.text().as_deref(), Some("ix"));
    t.echo(b"");
    assert_eq!((t.p.text().as_deref(), t.p.rollbacks), (Some("ix"), 0));
    t.echo(b"ix\x1b[K");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0));
}

#[test]
fn typing_wraps_onto_blank_next_row_and_stops_before_tui_border_row() {
    let mut t = Pane::new(10, 4, b"$ ");
    t.types_echoed("a");
    t.types_text("bcdefghij");
    assert_eq!(t.p.text().as_deref(), Some("bcdefghij"));
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((2, 1)), "wrapped onto row 1 col 2");
    t.echo(b"bcdefghij");
    assert_eq!((t.p.text(), t.p.is_active(), t.p.rollbacks), (None, false, 0));

    let mut t = Pane::new(10, 4, b"$ \r\n----------\x1b[1;3H");
    t.types_echoed("a");
    t.types_text("bcdefg");
    assert_eq!(t.p.text().as_deref(), Some("bcdefg"));
    t.types_text("h");
    assert_eq!(t.p.text().as_deref(), Some("bcdefg"));
}

#[test]
fn a_held_frame_keeps_guesses_and_checks_once_released() {
    let mut t = Pane::new(40, 4, b"$ ");
    t.screen.set_render_holds(true).unwrap();
    t.types_echoed("a");
    t.types_text("b");
    t.echo(b"\x1b[?2026hX");
    assert_eq!((t.p.text().as_deref(), t.p.rollbacks), (Some("b"), 0), "held: not checked");
    t.types_text("c");
    assert_eq!(t.p.text().as_deref(), Some("bc"));
    t.echo(b"\x08bc\x1b[?2026l");
    assert_eq!((t.p.text(), t.p.rollbacks), (None, 0));
}
