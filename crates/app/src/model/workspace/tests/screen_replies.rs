use super::*;
use crate::model::pane::{self, ScreenSetup};

fn answering(scheme: yori_vt::ColorScheme) -> ScreenSetup {
    ScreenSetup {
        answers: Some(yori_vt::Answers { scheme, cell_pixels: (8, 20), version: "yori test".into() }),
        ..ScreenSetup::default()
    }
}

#[test]
fn programs_queries_are_answered_only_while_the_pane_drives() {
    // The pane's own screen answers, sent as its input
    // while it drives; a watching pane's answers are dropped.
    let mut w = connected(None, vec![]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    let a = started(&mut w);
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    assert!(inputs(&w.take_effects(), a).is_empty(), "a watcher's answers are dropped");
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    assert_eq!(inputs(&w.take_effects(), a), vec![b"\x1b[1;1R".to_vec()]);
    // Told the scheme changed, having asked (mode 2031); not again for the same one.
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[?2031h")));
    w.take_effects();
    w.set_screen_setup(answering(yori_vt::ColorScheme::Light));
    assert_eq!(inputs(&w.take_effects(), a), vec![b"\x1b[?997;2n".to_vec()]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Light));
    assert!(inputs(&w.take_effects(), a).is_empty());
    // A watcher isn't told.
    w.panes.get_mut(&a).unwrap().presence.driver = None;
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    assert!(inputs(&w.take_effects(), a).is_empty());
}

#[test]
fn a_program_flooding_queries_gets_answers_only_within_the_budget() {
    // The review's case: 80,000 `CSI 6n` while the program reads
    // nothing. Only the burst goes; the rest is dropped and counted.
    let mut w = connected(None, vec![]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    let a = driving(&mut w);
    w.take_effects();
    // The clock stands still while it's fed, so only the burst goes
    // however long the feeding takes on a busy machine.
    w.replies_at = Some(std::time::Instant::now());
    let flood = b"\x1b[6n".repeat(80_000);
    for chunk in flood.chunks(64 << 10) {
        w.on_pane_event(a, Event::Output(Bytes::copy_from_slice(chunk)));
    }
    let sent_bytes = inputs(&w.take_effects(), a).concat();
    let sent = sent_bytes.len();
    let burst = pane::REPLY_BURST;
    assert!(sent <= burst && sent >= burst - 16, "the burst goes, and only it: {sent}");
    let answer = b"\x1b[1;1R".len();
    assert_eq!(w.panes[&a].replies_dropped as usize, 80_000 - sent / answer);
    // Every answer sent is whole.
    let answers = pane::split_answers(&sent_bytes);
    assert!(answers.iter().all(|r| r.starts_with(b"\x1b[") && r.ends_with(b"R")), "a cut answer");
    // The budget refills.
    let mut budget = pane::ReplyBudget::default();
    let t = std::time::Instant::now();
    assert!(budget.spend(t, pane::REPLY_BURST));
    assert!(!budget.spend(t, 1));
    assert!(budget.spend(t + std::time::Duration::from_secs(1), pane::REPLY_RATE));
    assert!(!budget.spend(t + std::time::Duration::from_secs(1), 1));
}

#[test]
fn answers_split_whole_and_wait_until_a_paste_has_ended() {
    let both = b"\x1b[1;1R\x1b]11;rgb:1111/1414/1919\x1b\\\x1bP1$r2 q\x1b\\";
    assert_eq!(
        pane::split_answers(both),
        vec![&b"\x1b[1;1R"[..], b"\x1b]11;rgb:1111/1414/1919\x1b\\", b"\x1bP1$r2 q\x1b\\"]
    );
    let mut w = connected(None, vec![]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    let a = driving(&mut w);
    w.take_effects();
    assert!(w.paste_to(a, bracketed(10 * PASTE_PIECE)));
    let mut sent = inputs(&w.take_effects(), a);
    // The program asks mid-paste: the answer waits.
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    assert!(inputs(&w.take_effects(), a).is_empty());
    while w.is_pasting() {
        w.pump_paste();
        sent.extend(inputs(&w.take_effects(), a));
    }
    assert_eq!(sent.last().map(Vec::as_slice), Some(&b"\x1b[1;1R"[..]), "after the paste's end");
    assert!(sent[sent.len() - 2].ends_with(PASTE_END));
    // A paste cut off: its end, then the answers.
    assert!(w.paste_to(a, bracketed(10 * PASTE_PIECE)));
    w.take_effects();
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    w.on_pane_event(a, Event::Error("refused".into()));
    let after = inputs(&w.take_effects(), a);
    assert_eq!(after, vec![PASTE_END.to_vec(), b"\x1b[1;1R".to_vec()]);
}
