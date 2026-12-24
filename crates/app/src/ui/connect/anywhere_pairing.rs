//! A pairing with a machine anywhere as it goes (the
//! board `AddMachineAnywhere`): reaching it through its relay, its code
//! to compare, done, or how it ended unpaired. The code and its answers
//! are any pairing's; the words are the board's.

use super::pieces::{Ink, Style, button, button_w, centred, para, text};
use super::{BUTTON, Hit, look};
use crate::language::messages::{connect, words};
use crate::language::{Message, Said, Theirs};
use crate::model::connect::anywhere::PAIR_ANYWHERE_COMMAND;
use crate::model::connect::{PairKind, Pairing, Stage};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::Scene;
use crate::ui::text::{Face, Fonts};

/// The done step's ✓ circle.
const TICK: f32 = 26.0;

/// The step the card's pairing anywhere is at, from `at`'s top. Where it
/// ends.
pub(super) fn step_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let Some(p) = &w.connect.pairing else { return at.y };
    let PairKind::Anywhere { relay } = &p.kind else { return at.y };
    match &p.stage {
        Stage::Waiting => reaching(s, ink, fonts, at, relay),
        Stage::Code { .. } => check(s, w, ink, fonts, at),
        Stage::Paired(name) => done(s, ink, fonts, at, (name, relay)),
        Stage::Mismatch(peer) => ended(
            s,
            ink,
            fonts,
            at,
            (p.head(""), connect::mismatch(Theirs::name(peer), Theirs::code(PAIR_ANYWHERE_COMMAND)).into()),
        ),
        Stage::Failed(why) => ended(s, ink, fonts, at, (connect::nothing_paired(), why.clone())),
    }
}

/// "Reaching it through relay.example.org…", and what it must answer with.
fn reaching(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: Rect, relay: &str) -> f32 {
    let ui = &ink.look.theme.ui;
    let head = Style { face: Face::UiSemibold, size: (ink.base * 15.0 / 13.0).round(), colour: ui.text };
    let y = centred(
        s,
        fonts,
        Rect::new(at.x, at.y + 20.0, at.w, 0.0),
        head,
        &ink.show(connect::reaching_through(Theirs::address(relay))),
    );
    let quiet = Style { face: Face::Ui, size: ink.small, colour: ui.label };
    let said = ink.show(connect::answers_with());
    centred(s, fonts, Rect::new(at.x, y + 4.0, at.w, 0.0), quiet, &said) + 12.0
}

/// Who answered, the code a box a digit, "Same code on both screens?" and
/// the answers, the other side's yes under them (or the wait for it), and
/// what it lets in.
fn check(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let Some(p @ Pairing { stage: Stage::Code { peer, fingerprint, code, lets_in, answered, peer_said_yes }, .. }) =
        &w.connect.pairing
    else {
        return at.y;
    };
    let line = |y: f32| Rect::new(at.x, y, at.w, 0.0);
    let quiet = Style { face: Face::Ui, size: ink.small, colour: ui.muted };
    let answered_by = connect::answered_through(Theirs::name(peer), Theirs::id(fingerprint.to_string()));
    let mut y = centred(s, fonts, line(at.y), quiet, &ink.show(answered_by));
    y = look::code(s, fonts, ui, line(y + 14.0), code) + 14.0;
    let ask = Style { face: Face::UiSemibold, size: (ink.base * 16.0 / 13.0).round(), colour: ui.text };
    y = centred(s, fonts, line(y), ask, &ink.show(p.head(""))) + 10.0;
    if answered.is_none() {
        y = answers(s, ink, fonts, line(y)) + 8.0;
        // Under the answers, so they never move under a click as it comes.
        if *peer_said_yes {
            let theirs = Style { face: Face::Ui, size: ink.small, colour: ui.running };
            y = centred(s, fonts, line(y), theirs, &ink.show(connect::they_say_so(Theirs::name(peer))));
        }
        y += 6.0;
    }
    let label = Style { face: Face::Ui, size: ink.small, colour: ui.label };
    centred(s, fonts, line(y), label, &ink.show(lets_in.clone()))
}

/// "They match" and "They don't", side by side in the middle. Where they end.
fn answers(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let (yes, no) = (ink.show(connect::they_match()), ink.show(connect::they_dont()));
    let (yes_w, no_w) = (button_w(fonts, ink, &yes), button_w(fonts, ink, &no));
    let x = at.x + ((at.w - yes_w - 8.0 - no_w) / 2.0).round();
    button(s, ink, fonts, x, at.y, &yes, &yes, Hit::Answer(true), true);
    button(s, ink, fonts, x + yes_w + 8.0, at.y, &no, &no, Hit::Answer(false), false);
    at.y + BUTTON
}

/// "Paired with travel-air" with its ✓ on a soft card, how it is reached
/// from now on, and Done.
fn done(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: Rect, (name, relay): (&str, &str)) -> f32 {
    let ui = &ink.look.theme.ui;
    let under = s.items.len();
    let top = at.y + 8.0;
    tick(s, ink, (at.x, top + 4.0));
    let tx = at.x + TICK + 12.0;
    text(
        s,
        fonts,
        Face::UiSemibold,
        ink.base,
        tx,
        top,
        20.0,
        ui.text,
        ink.show(connect::paired_with(Theirs::name(name))),
    );
    let owner = ink.show(connect::owner_now());
    text(s, fonts, Face::Ui, ink.small, tx, top + 20.0, 18.0, ui.muted, owner);
    let bottom = top + 38.0 + 8.0;
    look::section(s, ui, under, Rect::new(at.x, at.y, at.w, bottom - at.y));
    let y = para(
        s,
        fonts,
        ink.small,
        at.x,
        bottom + 18.0,
        at.w,
        ui.muted,
        &ink.show(connect::reached(Theirs::address(relay))),
    ) + 16.0;
    let done = ink.show(words::done());
    let bw = button_w(fonts, ink, &done);
    button(s, ink, fonts, at.x + at.w - bw, y, &done, &done, Hit::Done, true);
    y + BUTTON
}

/// The ✓ in a soft circle of the running colour, its corner at `at`.
fn tick(s: &mut Scene, ink: &Ink, at: (f32, f32)) {
    let ui = &ink.look.theme.ui;
    let (x, y) = at;
    s.rect(Rect::new(x, y, TICK, TICK), ui.running.with_alpha(0.18), TICK / 2.0);
    let stroke = crate::ui::files::STROKE + 0.5;
    let (cx, cy) = (x + TICK / 2.0, y + TICK / 2.0);
    s.line((cx - 5.0, cy), (cx - 1.5, cy + 3.5), stroke, ui.running);
    s.line((cx - 1.5, cy + 3.5), (cx + 5.0, cy - 3.5), stroke, ui.running);
}

/// How it ended unpaired, `(head, why)` on a soft card, and Try again.
fn ended(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: Rect, (head, why): (Message, Said)) -> f32 {
    let ui = &ink.look.theme.ui;
    let under = s.items.len();
    let top = at.y + 8.0;
    text(s, fonts, Face::UiSemibold, ink.base, at.x, top, 20.0, ui.text, ink.show(head));
    let bottom = para(s, fonts, ink.small, at.x, top + 24.0, at.w, ui.muted, &ink.show(why).capitalised()) + 8.0;
    look::section(s, ui, under, Rect::new(at.x, at.y, at.w, bottom - at.y));
    let y = bottom + 18.0;
    let again = ink.show(connect::try_again());
    let bw = button_w(fonts, ink, &again);
    button(s, ink, fonts, at.x + at.w - bw, y, &again, &again, Hit::ToPaste, false);
    y + BUTTON
}
