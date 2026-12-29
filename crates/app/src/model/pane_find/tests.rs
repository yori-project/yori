use super::*;
use crate::language::InEnglish as _;
use crate::model::layout::PaneId;
use bytes::Bytes;
use yori_client::{Event, Size};

/// A pane 30 columns by 5 rows that has printed `lines`, each ending a line.
fn pane_with(lines: &[&str]) -> Pane {
    let mut pane = Pane::new(PaneId(1), Size::new(30, 5));
    let text: String = lines.iter().map(|l| format!("{l}\r\n")).collect();
    pane.apply(Event::Redraw(Bytes::from(text)));
    pane.frame.update(&mut pane.screen);
    pane
}

/// Three needles: one ten rows back, two on one row nine rows back, then
/// filler down to the live screen.
fn needles() -> Pane {
    let mut lines = vec!["alpha Needle one"];
    lines.extend(["x"; 4]);
    lines.push("needle two NEEDLE three");
    lines.extend(["y"; 12]);
    pane_with(&lines)
}

fn found(pane: &Pane) -> &Found {
    &pane.find.field.as_ref().expect("find is open").found
}

/// The line of the match gone to, and whether it is in the view.
fn current_in_view(pane: &Pane) -> (usize, bool) {
    let m = found(pane).current().expect("a match is gone to");
    let view = pane.screen.scrollbar();
    (m.line, (view.offset as usize..(view.offset + view.len) as usize).contains(&m.line))
}

#[test]
fn typing_finds_over_the_history_and_goes_to_the_nearest_match_above_the_view() {
    let mut pane = needles();
    let now = Instant::now();
    // The view's rows are the history's, then the screen's, as find counts lines.
    let bar = pane.screen.scrollbar();
    assert_eq!(bar.total as usize, pane.screen.scrollback().len() + pane.screen.rows().len());
    pane.open_find(now);
    assert_eq!(*found(&pane), Found::Nothing);
    pane.type_in_find("needle", now);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("3 of 3"), "case ignored; none in view, so the last");
    assert_eq!(current_in_view(&pane), (5, true), "scrolled back to it");
    assert!(!pane.screen.viewport_at_bottom());
    pane.step_find(1);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("1 of 3"), "wraps");
    assert_eq!(current_in_view(&pane), (0, true));
    pane.step_find(-1);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("3 of 3"), "wraps back");
}

#[test]
fn match_case_and_regex_narrow_it_and_a_broken_pattern_says_whats_wrong() {
    let mut pane = needles();
    let now = Instant::now();
    pane.open_find(now);
    pane.type_in_find("needle", now);
    pane.toggle_find_case(now);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("1 of 1"));
    pane.toggle_find_case(now);
    assert_eq!(
        found(&pane).said().in_english().as_deref(),
        Some("2 of 3"),
        "the match gone to stays while it still matches"
    );
    pane.toggle_find_regex(now);
    pane.type_in_find("(", now);
    assert_eq!(*found(&pane), Found::Broken("unclosed group".into()));
    assert!(pane.lit().is_empty());
    pane.erase_in_find(now);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("2 of 3"), "the first at or after the view's top");
    pane.type_in_find("zzz", now);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("no matches"));
}

#[test]
fn opening_again_selects_the_words_and_what_is_typed_replaces_them() {
    let mut pane = needles();
    let now = Instant::now();
    pane.open_find(now);
    assert!(!pane.find.field.as_ref().unwrap().selected, "nothing to select yet");
    pane.type_in_find("needle", now);
    pane.close_find();
    assert!(!pane.find.is_open());
    pane.open_find(now);
    assert!(pane.find.field.as_ref().unwrap().selected);
    // It looks for its words again, from the view, which stayed on the match.
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("2 of 3"));
    pane.type_in_find("alpha", now);
    assert_eq!(pane.find.query.text, "alpha");
    pane.open_find(now);
    pane.erase_in_find(now);
    assert_eq!(pane.find.query.text, "", "Backspace takes selected words away whole");
    pane.type_in_find(&"n".repeat(500), now);
    assert_eq!(pane.find.query.text.chars().count(), FIELD_MAX_CHARS);
}

#[test]
fn output_is_found_again_when_due_and_the_view_stays_on_the_match() {
    let mut pane = needles();
    let now = Instant::now();
    pane.open_find(now);
    pane.type_in_find("needle", now);
    pane.frame.update(&mut pane.screen);
    let drawn = pane.seen().drawn_rows();
    pane.apply(Event::Output(Bytes::from_static(b"needle four\r\nmore\r\nand more\r\n")));
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.seen().drawn_rows(), drawn, "output doesn't move a view on a match");
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("3 of 3"), "not found again before it is due");
    assert_eq!(pane.refind_if_due(now), Refind::Due(now + REFIND_EVERY));
    assert_eq!(pane.refind_if_due(now + REFIND_EVERY), Refind::Looked);
    assert_eq!(
        found(&pane).said().in_english().as_deref(),
        Some("3 of 4"),
        "the count follows; the match gone to stays"
    );
    assert_eq!(pane.refind_if_due(now + REFIND_EVERY * 2), Refind::Idle, "nothing new: nothing to do");
    // Closed, the view stays where it is.
    pane.close_find();
    pane.frame.update(&mut pane.screen);
    assert_eq!(pane.seen().drawn_rows(), drawn);
    assert!(!pane.screen.viewport_at_bottom());
}

#[test]
fn a_view_on_a_match_on_the_live_screen_is_held_as_output_comes() {
    let mut pane = pane_with(&["a", "b", "c", "d", "e", "f", "needle"]);
    let now = Instant::now();
    pane.open_find(now);
    pane.type_in_find("needle", now);
    assert!(pane.screen.viewport_at_bottom(), "in view already: nothing scrolled");
    pane.apply(Event::Output(Bytes::from_static(b"1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n")));
    pane.refind_if_due(now + REFIND_EVERY);
    assert!(current_in_view(&pane).1, "held: the match is still in view");
    // With nothing found, the view follows output as before.
    pane.type_in_find("zzz", now);
    pane.scroll_to_bottom();
    pane.apply(Event::Output(Bytes::from_static(b"7\r\n")));
    assert!(pane.screen.viewport_at_bottom());
}

#[test]
fn on_the_alternate_screen_only_what_is_shown_is_found() {
    let mut pane = needles();
    let now = Instant::now();
    pane.apply(Event::Output(Bytes::from_static(b"\x1b[?1049h\x1b[Hshown needle\r\n")));
    pane.open_find(now);
    pane.type_in_find("needle", now);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("1 of 1"), "the history under it is out of reach");
    pane.apply(Event::Output(Bytes::from_static(b"needle again\r\n")));
    pane.refind_if_due(now + REFIND_EVERY);
    assert_eq!(found(&pane).said().in_english().as_deref(), Some("1 of 2"), "found again as it draws");
}

#[test]
fn the_matches_in_view_are_lit_in_their_columns_the_current_one_marked() {
    let mut pane = pane_with(&["日本 needle", "plain needle and NEEDLE"]);
    let now = Instant::now();
    pane.open_find(now);
    pane.type_in_find("needle", now);
    pane.frame.update(&mut pane.screen);
    let lit: Vec<(u16, u16, u16, bool)> = pane.lit().iter().map(|l| (l.row, l.from, l.to, l.current)).collect();
    // Row 0's two wide characters take four columns.
    assert_eq!(lit, [(0, 5, 11, true), (1, 6, 12, false), (1, 17, 23, false)]);
    pane.close_find();
    assert!(pane.lit().is_empty(), "closed: nothing lit");
}
