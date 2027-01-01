//! What is asked about a terminal is over everything a layout draws, and in
//! the middle of the window where nobody can see the terminal.

use super::*;
use crate::model::commands::Command;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::{Asked, Effect, Prompt};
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
/// The panes' left end is in the window.
const PAST_THE_END: &str = r#"{ "type": "row", "children": [
    { "type": "machines", "size": 1000, "min": 1000, "if-no-room": "shrink" },
    { "type": "panes", "size": 900, "min": 900 }
] }"#;
/// The panes' top is in the window.
const OFF_THE_FOOT: &str = r#"{ "type": "column", "children": [
    { "type": "machines", "size": 700, "min": 700, "if-no-room": "shrink" },
    { "type": "panes", "size": 400, "min": 400 }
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
pub(super) fn asked(root: &str) -> (T, PaneId) {
    let mut w = showing(root);
    w.win_mut().quick_start = None;
    let pane = w.layout.stored_focus().unwrap();
    let (me, kai) = (member(1, "me", true), member(2, "kai", false));
    w.panes.get_mut(&pane).unwrap().terminal = Some(yori_client::TerminalId::new("a"));
    w.on_pane_event(pane, Event::Redraw(bytes::Bytes::new()));
    w.on_pane_event(pane, Event::Watchers(vec![me.clone(), kai.clone()]));
    w.on_pane_event(pane, Event::Driver(Some(me)));
    w.on_pane_event(pane, Event::Asking(vec![kai]));
    assert_eq!(w.panes[&pane].askers().len(), 1);
    (w, pane)
}

fn question(pane: Option<PaneId>) -> Prompt {
    let action = Asked::Forget { machine: MachineId::new("aaaa"), leave: None, forget: true };
    let (text, confirm) = ("End this terminal?".into(), "End terminal".into());
    Prompt { text, confirm, dimmed: None, action, pane }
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

const SEEN: [(&str, &str); 3] =
    [("half covered", HALF_COVERED), ("past the end", PAST_THE_END), ("off the foot", OFF_THE_FOOT)];
const UNSEEN: [(&str, &str); 3] = [("covered", COVERED), ("no size", NO_SIZE), ("narrow", NARROW)];

#[test]
fn the_layouts_that_run_out_of_the_window_do() {
    for (how, root) in [("past the end", PAST_THE_END), ("off the foot", OFF_THE_FOOT)] {
        let w = showing(root);
        let (_, rect) = w.pane_rects()[0];
        assert!(rect.right() > 1800.0 || rect.bottom() > 1050.0, "{how}: {rect:?}");
        assert!(w.keyboard_pane().is_some(), "{how}: seen in part");
    }
}

/// The question in `w`, asked in `pane`, can be read and answered in the
/// window, and is in the middle of it if `in_the_middle`.
#[track_caller]
fn assert_asked(w: &mut T, pane: Option<PaneId>, in_the_middle: bool, how: &str) {
    w.win_mut().prompt = Some(question(pane));
    let s = scene(w);
    let yes = button(&s, &Target::PromptYes, how);
    assert_on_top(&s, "End this terminal?", how);
    if in_the_middle {
        assert!(yes.x > 1440.0 / 4.0 && yes.right() < 1440.0 * 3.0 / 4.0 && yes.y < 700.0, "{how}: {yes:?}");
    }
}

#[test]
fn a_question_is_over_every_float_and_in_the_middle_of_a_window_that_hides_what_it_is_about() {
    for (how, root) in SEEN.into_iter().chain(UNSEEN) {
        let in_the_middle = UNSEEN.contains(&(how, root));
        let (mut w, pane) = asked(root);
        assert_asked(&mut w, Some(pane), in_the_middle, how);
        assert_asked(&mut w, None, in_the_middle, &format!("{how}, about no pane"));
        w.win_mut().prompt = None;
        w.run(Command::Settings, &[]).unwrap();
        let view = w.layout.stored_focus().unwrap();
        assert_ne!(view, pane);
        assert_asked(&mut w, Some(view), in_the_middle, &format!("{how}, in a view"));
    }
}

#[test]
fn who_asks_to_drive_is_over_every_float_and_in_the_middle_of_a_window_that_hides_the_terminal() {
    for (how, root) in SEEN.into_iter().chain(UNSEEN) {
        let (w, pane) = asked(root);
        let s = scene(&w);
        let give = button(&s, &Target::HandOver(pane), how);
        let not_now = button(&s, &Target::NotNow(pane), how);
        let is_name = |item: &Item| matches!(item, Item::Text { text, .. } if text.text().starts_with("a/a · "));
        let is_named = s.items.iter().any(is_name);
        assert_eq!(is_named, UNSEEN.contains(&(how, root)), "{how}");
        if is_named {
            assert!(give.x > 1440.0 / 4.0 && give.right() < 1440.0 * 3.0 / 4.0, "{how}: {give:?}");
        }
        // Beside its words, between its rows and at its edge.
        for (x, y) in [(not_now.right(), give.y - 50.0), (give.x, give.y - 3.0), (give.x, give.bottom() + 3.0)] {
            assert_eq!(at(&s, x - 1.0, y), Some(Target::DriverCard), "{how}");
        }
    }
}

type Answer = fn(&mut T, PaneId);

#[test]
fn an_ask_is_answered_where_nobody_can_see_the_terminal() {
    for (how, root) in SEEN.into_iter().chain(UNSEEN) {
        let answers: [(&str, Answer); 4] = [
            ("its button", |w, pane| w.hand_over_in(pane).unwrap()),
            ("its key", |w, _| w.run(Command::HandOver, &[]).unwrap()),
            ("not now", |w, pane| w.not_now_in(pane).unwrap()),
            ("not now, by name", |w, _| w.run(Command::NotNow, &[]).unwrap()),
        ];
        for (n, (by, answer)) in answers.into_iter().enumerate() {
            let (mut w, pane) = asked(root);
            w.take_effects();
            answer(&mut w, pane);
            let kai = MemberId::for_tests(2);
            let told = w.take_effects().into_iter().any(|effect| match effect {
                Effect::Give { pane: p, to } => n < 2 && (p, to) == (pane, kai),
                Effect::NotNow { pane: p, by } => n >= 2 && (p, by) == (pane, kai),
                _ => false,
            });
            assert!(told, "{how}: {by}");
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
    w.win_mut().prompt = Some(question(Some(pane)));
    let yes = button(&scene(&w), &Target::PromptYes, "seen");
    for r in [give, yes] {
        assert!(is_in(r, rect) && r.bottom() > rect.bottom() - 120.0, "at its foot: {r:?} in {rect:?}");
    }
}
