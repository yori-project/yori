//! Tests for OSC 133 zero-RTT key #1, password disarming, mid-line insert &
//! delete, word/line deletion, word/line cursor motion, and overlay deduplication.

use super::super::*;
use super::Pane;

/// Helper returning the visible characters on row `row` after applying `overlay`.
fn rendered_row(t: &Pane, row: usize) -> String {
    let r = &t.frame.rows[row];
    let mut chars: Vec<char> = r
        .cells
        .iter()
        .map(|c| match r.cell_text(c) {
            "" => ' ',
            s => s.chars().next().unwrap_or(' '),
        })
        .collect();
    for cell in t.p.overlay(&t.frame).cells {
        if usize::from(cell.row) == row {
            chars[usize::from(cell.col)] = cell.text.unwrap_or(' ');
        }
    }
    chars.into_iter().collect::<String>().trim_end().to_string()
}

#[test]
fn osc_133_prompt_draws_first_key_immediately_and_disarms_on_enter_or_esc() {
    // Split OSC 133;B with ST terminator and params across two chunks.
    let mut t = Pane::new(40, 4, b"\x1b]133;A;aid=1\x07$ \x1b]133");
    assert!(!t.p.at_shell_prompt());
    t.echo(b";B\x1b\\");
    assert!(t.p.at_shell_prompt());

    // Very first character draws immediately in 0 ms!
    t.types_text("sudo ls");
    assert_eq!(t.p.text().as_deref(), Some("sudo ls"));
    assert_eq!(rendered_row(&t, 0), "$ sudo ls");

    // Enter immediately disarms prompt state BEFORE sudo's NoEcho can arrive.
    t.types(&[b"\r"]);
    assert!(!t.p.at_shell_prompt());
    t.echo(b"sudo ls\r\n\x1b]133;C\x07Password: ");
    t.types_text("secret");
    assert_eq!(t.p.text(), None, "password after Enter is never predicted");

    // Shell finishes and prints next prompt with OSC 133;B -> zero-RTT again.
    t.echo(b"\r\nok\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
    assert!(t.p.at_shell_prompt());
    // Esc (zsh/bash vi-mode) disarms immediately too.
    t.types(&[b"\x1b"]);
    assert!(!t.p.at_shell_prompt());
    t.types_text("k");
    assert_eq!(t.p.text(), None, "Esc disarmed prompt prediction");
}

#[test]
fn slow_link_with_osc_133_draws_every_single_key_before_echo() {
    let mut t = Pane::new(80, 10, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    let rtt = Duration::from_millis(250);
    let pace = Duration::from_millis(60);
    let mut drawn_before_echo = 0usize;
    for line in ["echo alpha", "git status", "cargo test", "ls -la src", "make check"] {
        let mut inflight: VecDeque<(Instant, Vec<u8>)> = VecDeque::new();
        let mut seen_cols = std::collections::BTreeSet::new();
        let mut record = |p: &Predictor, frame: &Frame| {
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
                record(&t.p, &t.frame);
            }
            let mut b = [0; 4];
            let bytes = ch.encode_utf8(&mut b).as_bytes().to_vec();
            t.types(&[&bytes]);
            record(&t.p, &t.frame);
            inflight.push_back((t.now + rtt, bytes));
            t.later(pace);
        }
        for (at, bytes) in inflight {
            t.now = t.now.max(at);
            t.echo(&bytes);
            record(&t.p, &t.frame);
        }
        drawn_before_echo += seen_cols.len();
        t.types(&[b"\r"]);
        t.later(rtt);
        t.echo(b"\r\n\x1b]133;C\x07\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
    }
    assert_eq!(drawn_before_echo, 50, "all 50/50 keys draw before echo with OSC 133 prompts");
    assert_eq!(t.p.rollbacks, 0);
}

#[test]
fn mid_line_insert_shifts_tail_right_and_handles_duplicate_letters() {
    let mut t = Pane::new(40, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_echoed("git comit");
    // Move left onto 'i' (col 9) and insert 'm'.
    t.types(&[b"\x1b[D", b"\x1b[D"]);
    t.echo(b"\x1b[2D");
    assert_eq!(t.screen.cursor(), (9, 0));

    t.types_text("m");
    assert_eq!(rendered_row(&t, 0), "$ git commit");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((10, 0)));
    // Shell inserts 'm' and redraws tail "it", cursor moves to col 10.
    t.echo(b"mit\x1b[2D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Duplicate letter insert: cursor on 'm' (col 8), insert another 'm'.
    t.types(&[b"\x1b[D", b"\x1b[D"]);
    t.echo(b"\x1b[2D");
    t.types_text("m");
    assert_eq!(rendered_row(&t, 0), "$ git commmit");
    t.echo(b""); // Still pending even though 'm' was already at col 8!
    assert!(t.p.is_active());
    t.echo(b"mmit\x1b[3D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn mid_line_backspace_and_forward_delete_shift_tail_left() {
    let mut t = Pane::new(40, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_echoed("git commmit");
    t.types(&[b"\x1b[D", b"\x1b[D"]);
    t.echo(b"\x1b[2D");
    assert_eq!(t.screen.cursor(), (11, 0));

    // Mid-line Backspace deletes col 10 ('m') and shifts "it" left.
    t.types(&[b"\x7f"]);
    assert_eq!(rendered_row(&t, 0), "$ git commit");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((10, 0)));
    t.echo(b"\x08it \x1b[3D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Forward Delete deletes col 10 ('i') and shifts "t" left.
    t.types(&[b"\x1b[3~"]);
    assert_eq!(rendered_row(&t, 0), "$ git commt");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((10, 0)));
    t.echo(b"t \x1b[2D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn word_delete_works_on_confirmed_unconfirmed_and_mixed_text() {
    // 1. Mixed confirmed ("hel") + unconfirmed ("lo"), Ctrl+W, then retype "hi".
    let mut t = Pane::new(40, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_echoed("git hel");
    t.types_text("lo");
    assert_eq!(rendered_row(&t, 0), "$ git hello");
    t.types(&[b"\x17"]);
    assert_eq!(rendered_row(&t, 0), "$ git");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((6, 0)));
    t.types_text("hi");
    assert_eq!(rendered_row(&t, 0), "$ git hi");
    // Remote echoes "lo", then Ctrl+W erases "hello", then echoes "hi".
    t.echo(b"lo");
    assert_eq!(rendered_row(&t, 0), "$ git hi", "no flicker while lo echoes before Ctrl+W");
    t.echo(b"\x1b[5D\x1b[Khi");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // 2. Pure unconfirmed word delete + shorter replacement ("world" -> "hi") settles cleanly.
    let mut t = Pane::new(40, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_echoed("echo ");
    t.types_text("world");
    t.types(&[b"\x1b\x7f"]);
    assert_eq!(rendered_row(&t, 0), "$ echo");
    t.types_text("hi");
    assert_eq!(rendered_row(&t, 0), "$ echo hi");
    t.echo(b"world\x1b[5D\x1b[Khi");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // 3. Alt+Backspace stops at '/', while Ctrl+W deletes across '/'.
    let mut t = Pane::new(40, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_echoed("cd foo/bar");
    t.types(&[b"\x1b\x7f"]);
    assert_eq!(rendered_row(&t, 0), "$ cd foo/");
    t.echo(b"\x1b[3D\x1b[K");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
    t.types(&[b"\x17"]);
    assert_eq!(rendered_row(&t, 0), "$ cd");
    t.echo(b"\x1b[4D\x1b[K");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn line_delete_and_word_line_motion_work_and_respect_boundaries() {
    let mut t = Pane::new(40, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_echoed("git commit -m fix");

    // WordLeft twice -> lands on "m" (col 14), third -> "commit" (col 6), LineStart -> origin (col 2).
    t.types(&[b"\x1bb", b"\x1bb"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((14, 0)));
    t.types(&[b"\x1bb"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((6, 0)));
    t.types(&[b"\x01"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((2, 0)));
    // No-op LineStart at origin keeps burst alive.
    t.types(&[b"\x01"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((2, 0)));
    t.echo(b"\x1b[1;3H");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // WordRight -> after "git" (col 5), LineEnd -> col 19.
    t.types(&[b"\x1bf"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((5, 0)));
    t.types(&[b"\x05"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((19, 0)));
    t.echo(b"\x1b[1;20H");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Cmd+Backspace / Ctrl+U clears entire line back to prompt origin, and typing resumes in 0 ms.
    t.types(&[b"\x15"]);
    assert_eq!(rendered_row(&t, 0), "$");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((2, 0)));
    t.types_text("ls");
    assert_eq!(rendered_row(&t, 0), "$ ls");
    t.echo(b"\x1b[1;3H\x1b[Kls");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Ctrl+K from middle deletes to end of line.
    t.types_echoed(" -la");
    t.types(&[b"\x01", b"\x1bf"]);
    t.echo(b"\x1b[1;5H");
    t.types(&[b"\x0b"]);
    assert_eq!(rendered_row(&t, 0), "$ ls");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((4, 0)));
    t.echo(b"\x1b[K");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn cold_ctrl_a_without_prompt_or_burst_is_not_predicted() {
    // e.g. tmux/screen prefix key before any burst is confirmed.
    let mut t = Pane::new(40, 4, b"$ some text");
    t.types(&[b"\x01"]);
    assert!(!t.p.shows(), "cold Ctrl+A must not jump cursor");
}

#[test]
fn overlay_deduplicates_erased_cells_so_no_stray_underline_draws() {
    let mut t = Pane::new(40, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_text("ab");
    t.types(&[b"\x7f"]);
    let cells = t.p.overlay(&t.frame).cells;
    assert_eq!(cells.iter().filter(|c| c.col == 3).count(), 1);
    assert_eq!(cells.iter().find(|c| c.col == 3).unwrap().text, None);
}

#[test]
fn wrapped_continuation_row_supports_editing_and_crossing_wrap_boundary() {
    // 10-column pane: "$ 12345678" fills row 0 (cols 0..10), "ab" wraps onto row 1.
    let mut t = Pane::new(10, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_echoed("12345678ab");
    assert_eq!(t.screen.cursor(), (2, 1));

    // Confirmed Backspace and Ctrl+W work on continuation row 1.
    t.types(&[b"\x7f"]);
    assert_eq!(rendered_row(&t, 1), "a");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((1, 1)));
    t.echo(b"\x08 \x08");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Left crosses from (0, 1) back to (9, 0) and Right crosses forward to (0, 1).
    t.types(&[b"\x1b[D"]);
    t.echo(b"\x1b[D");
    assert_eq!(t.screen.cursor(), (0, 1));
    t.types(&[b"\x1b[D"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((9, 0)));
    t.echo(b"\x1b[1;10H");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
    t.types(&[b"\x1b[C"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((0, 1)));
    t.echo(b"\x1b[2;1H");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Backspace at empty continuation row (0, 1) wraps back to erase (9, 0).
    t.types(&[b"\x1b[3~"]); // forward-delete 'a' on row 1
    t.echo(b" \x08");
    assert_eq!(t.screen.cursor(), (0, 1));
    t.types(&[b"\x7f"]);
    assert_eq!(rendered_row(&t, 0), "$ 1234567");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((9, 0)));
    t.echo(b"\x1b[1;10H \x1b[1;10H");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn idle_coding_agent_predicts_alphanumeric_first_key_but_guards_slash_and_blocked() {
    // Alt-screen coding agent TUI (no OSC 133).
    let mut t = Pane::new(40, 4, b"\x1b[?1049h> ");
    assert!(t.frame.alt_screen);
    t.p.set_agent_prompt(true);

    // Slash command '/' does NOT draw on key #1 (waits 1 RTT for slash menu).
    t.types_text("/");
    assert_eq!(t.p.text(), None, "slash command waits for echo");
    t.echo(b"\x1b[2;1H/model\x1b[1;3H"); // menu opened on row 1 -> undrawn dropped

    // Regular text prompt draws immediately in 0 ms!
    t.p.set_agent_prompt(true);
    t.types_text("fix the tests");
    assert_eq!(t.p.text().as_deref(), Some("fix the tests"));
    t.echo(b"fix the tests");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Enter disarms agent prompt immediately; Blocked (permission prompt) stays silent.
    t.types(&[b"\r"]);
    t.p.set_agent_prompt(false);
    t.echo(b"\r\nAllow? [y/n] ");
    t.types_text("y");
    assert_eq!(t.p.text(), None, "blocked permission prompt never predicts key #1");
}

#[test]
fn rgb_zsh_autosuggestions_never_lock_out_diverging_or_matching_typing() {
    // 1. Diverging fast typing ("exit") while RGB grey zsh-autosuggestions
    //    paints "cho hello world" right at the cursor after key #1 echoes.
    let mut t = Pane::new(60, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_text("exit");
    assert_eq!(t.p.text().as_deref(), Some("exit"));
    t.echo(b"e\x08\x1b[38;2;235;160;172me\x1b[39m\x1b[38;2;108;112;134mcho hello world\x1b[39m\x1b[15D");
    assert_eq!((t.p.text().as_deref(), t.p.rollbacks), (Some("xit"), 0), "RGB ghost text must not trigger WrongChar");
    t.echo(b"x\x1b[Kit");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // 2. Matching typing ("echo hello") across a space inside the RGB suggestion,
    //    both fast (in-flight) and after pausing on key #1's echo.
    let mut t = Pane::new(60, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_text("echo");
    t.echo(b"e\x08\x1b[38;2;235;160;172me\x1b[39m\x1b[38;2;108;112;134mcho hello\x1b[39m\x1b[9D");
    assert_eq!(
        (t.p.text().as_deref(), t.p.rollbacks),
        (Some("cho"), 0),
        "matching RGB ghost text must not prematurely confirm before echo"
    );
    t.echo(b"\x08\x1b[38;2;166;227;161mecho\x1b[39m\x1b[38;2;108;112;134m hello\x1b[39m\x1b[6D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
    // Now paused with RGB grey " hello" right at cursor (starting with a space!):
    t.types_text(" hello");
    assert_eq!(t.p.text().as_deref(), Some(" hello"), "overwrites leading space + RGB ghost word cleanly");
    assert_eq!(rendered_row(&t, 0), "$ echo hello", "never shifts ghost text right");
    t.echo(b" hello");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn rgb_autosuggestions_work_with_backspace_accept_and_mid_line_editing() {
    // 1. Backspace at frontier when zsh-autosuggestions immediately repaints
    //    the deleted character in RGB grey right under the cursor.
    let mut t = Pane::new(60, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_text("ec");
    t.echo(b"ec\x1b[38;2;108;112;134mho hello\x1b[39m\x1b[8D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
    t.types(&[b"\x7f"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((3, 0)));
    t.echo(b"\x08\x1b[38;2;108;112;134mcho hello\x1b[39m\x1b[9D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // 2. Right arrow at frontier with RGB suggestion yields to shell to accept it.
    t.types(&[b"\x1b[C"]);
    assert!(!t.p.shows(), "Right at frontier with ghost text closes burst cleanly");
    t.echo(b"cho hello");
    assert_eq!(t.p.rollbacks, 0);

    // 3. Mid-line insert & LineEnd respect typed_end and ignore trailing RGB ghost text.
    let mut t = Pane::new(60, 4, b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.types_text("git comit");
    t.echo(b"git comit\x1b[38;2;108;112;134m -m fix\x1b[39m\x1b[7D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
    t.types(&[b"\x1b[D", b"\x1b[D"]);
    t.echo(b"\x1b[2D");
    assert_eq!(t.screen.cursor(), (9, 0));
    t.types_text("m");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((10, 0)));
    // Only "it" shifts right into col 11; trailing " -m fix" is never shifted.
    assert_eq!(rendered_row(&t, 0), "$ git commit-m fix");
    t.echo(b"mit\x1b[38;2;108;112;134m -m fix\x1b[39m\x1b[9D");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
    t.types(&[b"\x05"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((12, 0)), "LineEnd stops at typed_end, not ghost text");
    t.echo(b"\x1b[2C");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}

#[test]
fn mid_line_osc_133_prompt_redraw_preserves_original_prompt_origin() {
    let mut t = Pane::new(60, 4, b"\x1b]133;A\x07dir $ \x1b]133;B\x07");
    t.types_text("echo hi");
    // Async prompt refresh (`zle reset-prompt`) re-emits 133;A ... 133;B mid-command.
    t.echo(b"\r\x1b]133;A\x07dir $ \x1b]133;B\x07echo hi");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
    assert!(t.p.at_shell_prompt());

    // Ctrl+A must still jump to col 6 (true prompt end), not col 13 (mid-line cursor).
    t.types(&[b"\x01"]);
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((6, 0)));
    t.echo(b"\x1b[1;7H");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));

    // Ctrl+U after moving back to end still clears all the way to col 6.
    t.types(&[b"\x05"]);
    t.echo(b"\x1b[1;14H");
    t.types(&[b"\x15"]);
    assert_eq!(rendered_row(&t, 0), "dir $");
    assert_eq!(t.p.overlay(&t.frame).cursor, Some((6, 0)));
    t.echo(b"\x1b[1;7H\x1b[K");
    assert_eq!((t.p.is_active(), t.p.rollbacks), (false, 0));
}
