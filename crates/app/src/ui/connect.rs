//! Add a machine's card, drawn
//! over the window as Jump anywhere's is: its scrim, card, border and
//! radius, about 480 px wide and as tall as what it holds. Its title and
//! a close ✕, then one of:
//!
//! - **The list**: "Waiting nearby" (the machines announcing
//!   themselves, each with Add; with none, what to do on the other machine,
//!   its command copyable), "Your SSH hosts" (each with Add), "Or an
//!   address" (a field with suggestions, and Add), and at the foot "Let
//!   another device add this one" and "Advanced".
//! - **An SSH run**: its steps, ticked as each is done, the
//!   current one with our spinner; its questions as buttons; why it failed
//!   in one plain line, with Try again and Show details.
//! - **A pairing**: the code large, "Same code on both
//!   screens?", They match / They don't, and one line of what it lets in.
//! - **Advanced**: a device key, its address and a name, and Add.
//!
//! Small headings are the sidebar's group labels (spaced dim capitals);
//! lines and icons are 1.5 px (`files::STROKE`).

mod anywhere_pairing;
mod back;
mod bootstrap;
mod events;
mod look;
mod nearby;
mod paste;
mod pieces;
mod run;
mod run_there;
mod show;
mod ssh_hosts;
#[cfg(test)]
mod tests;
use super::scene::{Item, Look, Scene, Target, over};
use super::text::{Face, Fonts};
use crate::language::Theirs;
use crate::language::messages::{chat, connect, machines, sharing, words};
use crate::model::connect::anywhere::View;
use crate::model::connect::{Added, Asked, FieldId, KEY_COMMAND, PairKind, Stage, StepState};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use pieces::{Ink, button, button_w, field, field_box, heading, link, para, text};
use run::{run_view, step_mark};

/// Something clickable on the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Outside the card: a click closes it.
    Outside,
    /// The card itself: a click stops editing a field.
    Card,
    /// Its ✕: closes it.
    Close,
    /// "Add" on a machine waiting nearby, by its name.
    Pair(String),
    /// "Add" on one of your SSH hosts.
    AddHost(String),
    /// "Add" by the address field.
    AddAddress,
    /// Retry in a window with panes.
    AnotherWindow,
    /// A suggestion under the address field.
    Suggest(String),
    /// A text field.
    Field(FieldId),
    /// "Look again".
    LookAgain,
    /// Copy this text (a command, a config line).
    Copy(String),
    /// "They match" (true), or "They don't", "Cancel", "Stop" and "Close"
    /// (false).
    Answer(bool),
    /// "Let another device add this one", "Or let it add this one".
    OpenWindow,
    /// "Pair" under Not nearby, and "Try again" after a pairing anywhere:
    /// the address to paste.
    ToPaste,
    /// "Pair" on the paste step: dial the address typed.
    PairAnywhere,
    /// "Done" once paired from anywhere: the list again.
    Done,
    /// "Advanced": the device key.
    Advanced,
    /// "Back": the list again (from Advanced, a run that failed, or any
    /// step of adding a machine anywhere, stopping what is under way).
    Back,
    /// "Add" on Advanced's device key.
    AddKey,
    /// An SSH run's question answered: Install / Cancel, Keep them running
    /// / Not now.
    Run(Asked, bool),
    /// The run's terminal: "Answer in a terminal" (true: the card comes
    /// back once it moves on) or "Show details".
    ShowRun(bool),
    /// "Try again" on a run that failed.
    TryAgain,
    /// "Send": the password ssh asks for, typed into its terminal.
    SendPassword,
    /// "Cancel" while a run goes on: Ctrl-C in its terminal.
    CancelRun,
    /// Open the remote-only SSH bootstrap command in an external terminal.
    LaunchBootstrap,
}

/// The card's widest (about 480 px).
const WIDTH: f32 = 480.0;
/// Its padding.
const PAD: f32 = 26.0;
/// The title's line.
const TITLE: f32 = 32.0;
/// A field's height.
const FIELD: f32 = 40.0;
/// A machine's row in a list.
const ROW: f32 = 52.0;
/// A button's height.
const BUTTON: f32 = 32.0;
/// A step's row in a run.
const STEP: f32 = 40.0;
/// The room kept between the card's foot and the window's.
const MARGIN: f32 = 16.0;

/// Draw the card over everything (a scrim, then the card), with its hits
/// on top: a click outside closes it.
pub fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let ink = Ink::new(look);
    let (sw, sh) = s.size;
    s.rect(Rect::new(0.0, 0.0, sw, sh), ui.window.with_alpha(0.55), 0.0);
    s.unnamed_area(Rect::new(0.0, 0.0, sw, sh), Target::Connect(Hit::Outside));
    let width = (sw - 48.0).clamp(280.0, WIDTH);
    let top = (sh * 0.12).clamp(16.0, 96.0).round();
    let card = Rect::new(((sw - width) / 2.0).round(), top, width, 0.0);
    // As tall as what it holds: its box and hit are sized once it's drawn.
    let (item, hit) = (s.items.len(), s.hits.len());
    s.boxed(card, ui.dialog, Rgba::default(), 0.0, 18.0);
    s.unnamed_area(card, Target::Connect(Hit::Card));
    let x = card.x + PAD;
    let inner = width - 2.0 * PAD;
    let mut y = card.y + PAD;

    // The title, and the ✕.
    let tx = back::back_arrow(s, w, &ink, Rect::new(x, y, TITLE, TITLE));
    text(s, fonts, Face::UiSemibold, look.ui_size * 20.0 / 13.0, tx, y, TITLE, ui.text, ink.show(w.connect.title()));
    let close = Rect::new(card.right() - PAD - TITLE + 4.0, y, TITLE, TITLE);
    let hovered = ink.hovered(&Hit::Close);
    s.rect(close, if hovered { ui.selected } else { over(ui.text.with_alpha(0.08), ui.dialog) }, close.h / 2.0);
    let (cx, cy, r) = (close.x + close.w / 2.0, close.y + close.h / 2.0, 4.5);
    let colour = if hovered { ui.text } else { ui.label };
    s.line((cx - r, cy - r), (cx + r, cy + r), super::files::STROKE, colour);
    s.line((cx - r, cy + r), (cx + r, cy - r), super::files::STROKE, colour);
    s.hit_area(close, Target::Connect(Hit::Close), ink.show(connect::close_card()));
    y += TITLE + 16.0;

    y = draw_body(s, w, &ink, fonts, Rect::new(x, y, inner, sh - y));
    let height = y + PAD - card.y;
    if let Some(Item::Rect { rect, .. }) = s.items.get_mut(item) {
        rect.h = height;
    }
    if let Some(h) = s.hits.get_mut(hit) {
        h.rect.h = height;
    }
}

/// Draw the active page of the Connect card inside `room` and return where it
/// ends.
fn draw_body(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, room: Rect) -> f32 {
    let at = Rect::new(room.x, room.y, room.w, 0.0);
    match (w.connect.shows(), w.connect.anywhere_view()) {
        ("run", _) => run_view(s, w, ink, fonts, room.x, room.y, room.w),
        ("bootstrap", _) => bootstrap::bootstrap_view(s, w, ink, fonts, at),
        (_, Some(View::Paste)) => paste::paste_view(s, w, ink, fonts, at),
        (_, Some(View::Show)) => show::show_view(s, w, ink, fonts, at),
        (_, Some(_)) => anywhere_pairing::step_view(s, w, ink, fonts, at),
        ("pairing", _) => pairing_view(s, w, ink, fonts, room.x, room.y, room.w),
        ("advanced", _) => advanced_view(s, w, ink, fonts, room.x, room.y, room.w),
        _ => list_view(s, w, ink, fonts, room),
    }
}

/// The list, from `at`'s top, `at` reaching to the window's foot:
/// waiting nearby, then the rest of the list. Where it ends.
fn list_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    // The rest is drawn aside first to measure it: the machines nearby
    // have the room it leaves in the window, as many rows as fit.
    let mut aside = Scene { size: s.size, ..Scene::default() };
    let rest = rest_of_list(&mut aside, w, ink, fonts, Rect::new(at.x, 0.0, at.w, 0.0));
    let room = Rect::new(at.x, at.y, at.w, at.h - rest - PAD - MARGIN);
    let y = nearby::waiting_nearby(s, w, ink, fonts, room);
    rest_of_list(s, w, ink, fonts, Rect::new(at.x, y, at.w, 0.0))
}

/// What follows waiting nearby, from `at`'s top: not nearby, your SSH hosts, an
/// address, and the foot's two links. Where it ends.
fn rest_of_list(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let c = &w.connect;
    let (x, inner) = (at.x, at.w);
    let line_h = ink.line_h();
    let add = ink.show(chat::add());
    let unavailable = w.anywhere_unavailable();
    let mut y = paste::not_nearby(s, ink, fonts, Rect::new(x, at.y + 24.0, inner, 0.0), unavailable);

    y = ssh_hosts::to_add(s, ink, fonts, Rect::new(x, y, inner, 0.0), &w.hosts_to_add());

    // Or an address.
    y = heading(s, ink, fonts, x, y + 24.0, &ink.show(connect::or_address()), None);
    let bw = button_w(fonts, ink, &add);
    let fw = inner - bw - 8.0;
    let bottom = field_box(
        s,
        ink,
        fonts,
        w,
        FieldId::Address,
        Rect::new(x, y, fw, FIELD),
        &ink.show(Theirs::address("user@host")),
        true,
    );
    let name = ink.show(connect::add_address());
    button(s, ink, fonts, x + inner - bw, y + (FIELD - BUTTON) / 2.0, &add, &name, Hit::AddAddress, true);
    y = bottom;
    if c.editing == Some(FieldId::Address) {
        y = ssh_hosts::suggestions(s, ink, fonts, c, Rect::new(x, y, inner, 0.0));
    }
    if let Some(why) = &c.refused {
        y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.needs_you_text, &ink.show(why.clone()));
    }

    if w.connect_elsewhere().is_some() {
        let label = ink.show(crate::language::messages::layouts::use_other());
        link(s, ink, fonts, x, y, line_h, &label, Hit::AnotherWindow);
        y += line_h;
    }

    // The foot.
    y += 18.0;
    s.rect(Rect::new(x, y, inner, 1.0), ui.divider, 0.0);
    y += 12.0;
    if !w.machines.remote_only {
        link(s, ink, fonts, x, y, line_h, &ink.show(connect::let_another()), Hit::OpenWindow);
    }
    let advanced = ink.show(connect::advanced());
    let aw = fonts.measure(Face::Ui, ink.small, advanced.text());
    link(s, ink, fonts, x + inner - aw, y, line_h, &advanced, Hit::Advanced);
    y + line_h
}

/// A pairing: its first line, the code large, a box a digit,
/// one line of what it lets in, and the answers, the other side's yes
/// under them. Where it ends.
#[allow(clippy::too_many_arguments)] // a part of the card: where, and what
fn pairing_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, x: f32, y: f32, inner: f32) -> f32 {
    let ui = &ink.look.theme.ui;
    let Some(p) = &w.connect.pairing else { return y };
    let this = w.machines.local().name.clone();
    let head_colour = match p.stage {
        Stage::Failed(_) => ui.needs_you_text,
        Stage::Paired(_) => ui.running,
        _ => ui.text,
    };
    let mut y = y;
    if matches!(p.stage, Stage::Waiting) {
        step_mark(s, ink, StepState::Current, x + 8.0, y + 12.0);
        y = para(s, fonts, ink.base, x + 26.0, y, inner - 26.0, head_colour, &ink.show(p.head(&this)));
    } else {
        let size = (ink.base * 15.0 / 13.0).round();
        let lh = (size * 1.4).round();
        for line in fonts.wrap(Face::UiSemibold, size, &ink.show(p.head(&this)), inner) {
            text(s, fonts, Face::UiSemibold, size, x, y, lh, head_colour, line);
            y += lh;
        }
    }
    if let Stage::Code { code, lets_in, answered, peer_said_yes, peer, .. } = &p.stage {
        // The code, a box a digit.
        y = look::code(s, fonts, ui, Rect::new(x, y + 12.0, inner, 0.0), code) + 12.0;
        y = para(s, fonts, ink.small, x, y, inner, ui.muted, &ink.show(lets_in.clone())) + 10.0;
        if answered.is_none() {
            let (yes, no) = (ink.show(connect::they_match()), ink.show(connect::they_dont()));
            let bw = button(s, ink, fonts, x, y, &yes, &yes, Hit::Answer(true), true);
            button(s, ink, fonts, x + bw + 8.0, y, &no, &no, Hit::Answer(false), false);
            y += BUTTON;
            // Under the answers, so they never move under a click as it comes.
            if *peer_said_yes {
                let said = ink.show(connect::they_say_so(Theirs::name(peer)));
                y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.running, &said);
            }
        }
    } else {
        if let (Stage::Waiting, PairKind::Window, true) = (&p.stage, &p.kind, w.connect.window_for_networks()) {
            let hint = connect::on_the_other_device(connect::waiting_nearby(), Theirs::code("yori pair --nearby"));
            y = para(s, fonts, ink.small, x + 26.0, y, inner - 26.0, ui.label, &ink.show(hint));
        }
        y += 12.0;
        let label = ink.show(match (&p.stage, &p.kind) {
            (Stage::Waiting, PairKind::Window) => machines::stop(),
            (Stage::Waiting, _) => words::cancel(),
            _ => sharing::close(),
        });
        button(s, ink, fonts, x, y, &label, &label, Hit::Answer(false), false);
        y += BUTTON;
    }
    if let Some(note) = &p.note {
        y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.label, &ink.show(note.clone()));
    }
    y
}

/// Advanced: a device key, its address and a name, and Add. Where it ends.
#[allow(clippy::too_many_arguments)] // a part of the card: where, and what
fn advanced_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, x: f32, y: f32, inner: f32) -> f32 {
    let ui = &ink.look.theme.ui;
    let c = &w.connect;
    let line_h = ink.line_h();
    let mut y = heading(s, ink, fonts, x, y, &ink.show(connect::by_key()), None);
    let about = connect::by_key_about(Theirs::code("yori trust add"), Theirs::code(KEY_COMMAND));
    y = para(s, fonts, ink.small, x, y, inner, ui.muted, &ink.show(about)) + 8.0;
    let hint = ink.show(connect::key_example(Theirs::code(KEY_COMMAND)));
    y = field(s, ink, fonts, w, FieldId::Key, x, y, inner, &hint, true);
    y += 10.0;
    let hint = ink.show(Theirs::address("build.example.com:4710"));
    y = field(s, ink, fonts, w, FieldId::KeyAddress, x, y, inner, &hint, true);
    y += 10.0;
    y = field(s, ink, fonts, w, FieldId::KeyName, x, y, inner, &ink.show(connect::name_hint()), false);
    y += 16.0;
    let add = ink.show(chat::add());
    let bw = button_w(fonts, ink, &add);
    button(s, ink, fonts, x + inner - bw, y, &add, &ink.show(connect::add_device()), Hit::AddKey, true);
    link(s, ink, fonts, x, y + (BUTTON - line_h) / 2.0, line_h, &ink.show(words::back()), Hit::Back);
    y += BUTTON;
    if let Some(why) = &c.refused {
        y = para(s, fonts, ink.small, x, y + 10.0, inner, ui.needs_you_text, &ink.show(why.clone()));
    }
    match &c.added {
        Some(a) => {
            let (t, colour) = match a {
                Added::Adding => (connect::adding_key(), ui.label),
                Added::Done(t) => (connect::key_done(t.clone()), ui.running),
                Added::Failed(t) => (connect::key_not_added(t.clone()), ui.needs_you_text),
            };
            para(s, fonts, ink.small, x, y + 10.0, inner, colour, &ink.show(t))
        }
        None => y,
    }
}
