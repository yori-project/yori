//! What is asked about a terminal is over everything a layout draws, and in
//! the middle of the window where nobody can see the terminal.

use super::*;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::{Asked, Prompt};
use yori_client::{Event, Fingerprint, Member, MemberId, Role};

const COVERED: &str = r#"{ "type": "panes", "floats": [
    { "type": "machines", "width": { "share": 1 }, "height": { "share": 1 } }
] }"#;
const HALF_COVERED: &str = r#"{ "type": "panes", "floats": [
    { "type": "machines", "at": "bottom", "width": { "share": 1 }, "height": { "share": 0.5 } }
] }"#;
const NO_SIZE: &str = r#"{ "type": "row", "children": [
    { "type": "panes", "size": 0, "min": 0 }, { "type": "machines", "size": 1400, "max": 1400 }
] }"#;
/// Its left end is in the window.
const PAST_THE_END: &str = r#"{ "type": "row", "children": [
    { "type": "machines", "size": 1140, "min": 1140 }, { "type": "panes", "min": 900 }
] }"#;
/// Seen, and too narrow for a question.
const NARROW: &str = r#"{ "type": "row", "children": [
    { "type": "panes", "size": 120, "min": 0 }, { "type": "machines", "size": 1300, "max": 1300 }
] }"#;

fn member(id: u64, name: &str, you: bool) -> Member {
    Member {
        id: MemberId::for_tests(id),
        name: name.into(),
        fingerprint: Fingerprint::parse(&format!("{:016x}", 0xa000 + id)),
        role: if you { Role::Owner } else { Role::Editor },
        is_you: you,
        counted_as: None,
        this_connection: false,
    }
}

/// `w`'s person is asked whether to end `pane`, and kai asks to drive it.
fn asked(root: &str) -> (T, PaneId) {
    let mut w = showing(root);
    w.win_mut().quick_start = None;
    let pane = w.layout.stored_focus().unwrap();
    let (me, kai) = (member(1, "me", true), member(2, "kai", false));
    w.on_pane_event(pane, Event::Redraw(bytes::Bytes::new()));
    w.on_pane_event(pane, Event::Watchers(vec![me.clone(), kai.clone()]));
    w.on_pane_event(pane, Event::Driver(Some(me)));
    w.on_pane_event(pane, Event::Asking(vec![kai]));
    assert_eq!(w.panes[&pane].askers().len(), 1);
    (w, pane)
}

fn question(pane: PaneId) -> Prompt {
    let action = Asked::Forget { machine: MachineId::new("aaaa"), leave: None, forget: true };
    let (text, confirm) = ("End this terminal?".into(), "End terminal".into());
    Prompt { text, confirm, dimmed: None, action, pane: Some(pane) }
}

fn is_in(r: Rect, outer: Rect) -> bool {
    r.x >= outer.x && r.y >= outer.y && r.right() <= outer.right() && r.bottom() <= outer.bottom()
}

/// The button for `target`, which nothing drawn after it is over: it can be
/// clicked, in the window.
#[track_caller]
fn button(s: &Scene, target: &Target, how: &str) -> Rect {
    let hit = s.hits.iter().find(|hit| hit.target == *target).unwrap_or_else(|| panic!("{how}: no {target:?}"));
    let middle = (hit.rect.x + hit.rect.w / 2.0, hit.rect.y + hit.rect.h / 2.0);
    assert_eq!(at(s, middle.0, middle.1).as_ref(), Some(target), "{how}");
    let whole = Rect::new(0.0, 0.0, s.size.0, s.size.1);
    assert!(is_in(hit.rect, whole), "{how}: {:?}", hit.rect);
    hit.rect
}

/// Nothing but what is asked is drawn after its first word.
#[track_caller]
fn assert_on_top(s: &Scene, words: &str, how: &str) {
    let is_it = |item: &&Item| matches!(item, Item::Text { text, .. } if text.text() == words);
    let texts = s.items.iter().filter(|item| matches!(item, Item::Text { .. }));
    let after = texts.skip_while(|item| !is_it(item)).count();
    assert!((1..=6).contains(&after), "{how}: {after} texts from it on");
}

#[test]
fn a_question_is_over_every_float_and_in_the_middle_of_a_window_that_hides_its_terminal() {
    let whole = (1440.0 / 4.0, 1440.0 * 3.0 / 4.0);
    let seen = [("half covered", HALF_COVERED), ("past the end", PAST_THE_END)];
    let unseen = [("covered", COVERED), ("no size", NO_SIZE), ("narrow", NARROW)];
    for (how, root) in seen.into_iter().chain(unseen) {
        let (mut w, pane) = asked(root);
        w.win_mut().prompt = Some(question(pane));
        let s = scene(&w);
        let yes = button(&s, &Target::PromptYes, how);
        assert_on_top(&s, "End this terminal?", how);
        if unseen.contains(&(how, root)) {
            assert!(yes.x > whole.0 && yes.right() < whole.1 && yes.y < 700.0, "{how}: {yes:?}");
        }
    }
}

#[test]
fn who_asks_to_drive_is_over_every_float_and_in_the_middle_of_a_window_that_hides_the_terminal() {
    let unseen = [("covered", COVERED), ("no size", NO_SIZE), ("narrow", NARROW)];
    for (how, root) in unseen.into_iter().chain([("half covered", HALF_COVERED)]) {
        let (w, pane) = asked(root);
        let s = scene(&w);
        let give = button(&s, &Target::HandOver(pane), how);
        if unseen.contains(&(how, root)) {
            assert!(give.x > 1440.0 / 4.0 && give.right() < 1440.0 * 3.0 / 4.0, "{how}: {give:?}");
        }
    }
}

#[test]
fn a_question_and_who_asks_are_in_a_terminal_that_can_be_seen() {
    let (mut w, pane) = asked(
        r#"{ "type": "row", "children": [{ "type": "machines", "size": 700, "max": 700 }, { "type": "panes" }] }"#,
    );
    let (_, rect) = w.pane_rects()[0];
    let give = button(&scene(&w), &Target::HandOver(pane), "seen");
    w.win_mut().prompt = Some(question(pane));
    let yes = button(&scene(&w), &Target::PromptYes, "seen");
    for r in [give, yes] {
        assert!(is_in(r, rect) && r.bottom() > rect.bottom() - 120.0, "at its foot: {r:?} in {rect:?}");
    }
}
