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
#[cfg(test)]
mod tests;

use super::scene::{Item, Look, Scene, Target, over};
use super::text::{Face, Fonts};
use crate::model::connect::anywhere::View;
use crate::model::connect::{Added, Asked, Connect, FieldId, PairKind, Stage, StepState};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use pieces::{Ink, button, button_w, field, field_box, heading, link, para, text, wrap};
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
/// A host's row.
const HOST_ROW: f32 = 48.0;
/// A button's height.
const BUTTON: f32 = 32.0;
/// A suggestion's height.
const CHIP: f32 = 24.0;
/// A step's row in a run.
const STEP: f32 = 40.0;
/// The most SSH hosts listed.
const MAX_HOST_ROWS: usize = 6;
/// The room kept between the card's foot and the window's.
const MARGIN: f32 = 16.0;

/// Draw the card over everything (a scrim, then the card), with its hits
/// on top: a click outside closes it.
pub fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let ink = Ink::new(look);
    let (sw, sh) = s.size;
    s.rect(Rect::new(0.0, 0.0, sw, sh), ui.window.with_alpha(0.55), 0.0);
    s.hit_area(Rect::new(0.0, 0.0, sw, sh), Target::Connect(Hit::Outside), "");
    let width = (sw - 48.0).clamp(280.0, WIDTH);
    let top = (sh * 0.12).clamp(16.0, 96.0).round();
    let card = Rect::new(((sw - width) / 2.0).round(), top, width, 0.0);
    // As tall as what it holds: its box and hit are sized once it's drawn.
    let (item, hit) = (s.items.len(), s.hits.len());
    s.boxed(card, ui.dialog, Rgba::default(), 0.0, 18.0);
    s.hit_area(card, Target::Connect(Hit::Card), "");
    let x = card.x + PAD;
    let inner = width - 2.0 * PAD;
    let mut y = card.y + PAD;

    // The title, and the ✕.
    let tx = back::back_arrow(s, w, &ink, Rect::new(x, y, TITLE, TITLE));
    text(s, fonts, Face::UiSemibold, look.ui_size * 20.0 / 13.0, tx, y, TITLE, ui.text, w.connect.title());
    let close = Rect::new(card.right() - PAD - TITLE + 4.0, y, TITLE, TITLE);
    let hovered = ink.hovered(&Hit::Close);
    s.rect(close, if hovered { ui.selected } else { over(ui.text.with_alpha(0.08), ui.dialog) }, close.h / 2.0);
    let (cx, cy, r) = (close.x + close.w / 2.0, close.y + close.h / 2.0, 4.5);
    let colour = if hovered { ui.text } else { ui.label };
    s.line((cx - r, cy - r), (cx + r, cy + r), super::files::STROKE, colour);
    s.line((cx - r, cy + r), (cx + r, cy - r), super::files::STROKE, colour);
    s.hit_area(close, Target::Connect(Hit::Close), "Close the card");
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
    let unavailable = w.anywhere_unavailable();
    let mut y = paste::not_nearby(s, ink, fonts, Rect::new(x, at.y + 24.0, inner, 0.0), unavailable.as_deref());

    // Your SSH hosts not yet added.
    let hosts = w.hosts_to_add();
    if !hosts.is_empty() {
        y = heading(s, ink, fonts, x, y + 24.0, "Your SSH hosts", None) + 6.0;
        let (under, top) = (s.items.len(), y);
        for (i, host) in hosts.iter().take(MAX_HOST_ROWS).enumerate() {
            if i > 0 {
                s.rect(Rect::new(x, y, inner, 1.0), ui.divider, 0.0);
            }
            let bw = button_w(fonts, ink, "Add");
            // A server: an SSH host is one.
            super::sidebar::server_icon(s, x + 1.0, y + HOST_ROW / 2.0 - 7.0, 14.0, ui.label);
            let shown = fonts.fit(Face::Mono, ink.base, host, inner - bw - 12.0 - 22.0);
            text(s, fonts, Face::Mono, ink.base, x + 22.0, y, HOST_ROW, ui.text, shown);
            let name = format!("Add {host} over SSH");
            let hit = Hit::AddHost(host.clone());
            button(s, ink, fonts, x + inner - bw, y + (HOST_ROW - BUTTON) / 2.0, "Add", &name, hit, false);
            y += HOST_ROW;
        }
        look::section(s, ui, under, Rect::new(x, top, inner, y - top));
    }

    // Or an address.
    y = heading(s, ink, fonts, x, y + 24.0, "Or an address", None);
    let bw = button_w(fonts, ink, "Add");
    let fw = inner - bw - 8.0;
    let bottom = field_box(s, ink, fonts, w, FieldId::Address, Rect::new(x, y, fw, FIELD), "user@host", true);
    button(s, ink, fonts, x + inner - bw, y + (FIELD - BUTTON) / 2.0, "Add", "Add address", Hit::AddAddress, true);
    y = bottom;
    if c.editing == Some(FieldId::Address) {
        y = suggestions(s, ink, fonts, c, Rect::new(x, y, inner, 0.0));
    }
    if let Some(why) = &c.refused {
        y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.needs_you_text, why);
    }

    // The foot.
    y += 18.0;
    s.rect(Rect::new(x, y, inner, 1.0), ui.divider, 0.0);
    y += 12.0;
    if !w.machines.remote_only {
        link(s, ink, fonts, x, y, line_h, "Let another device add this one", Hit::OpenWindow);
    }
    let aw = fonts.measure(Face::Ui, ink.small, "Advanced");
    link(s, ink, fonts, x + inner - aw, y, line_h, "Advanced", Hit::Advanced);
    y + line_h
}

/// The SSH hosts a typed address might be, as chips under the field at
/// `at`'s top, as many as fit its width: where they end.
fn suggestions(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, c: &Connect, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let (x, inner, y) = (at.x, at.w, at.y);
    let mut cx = x;
    let mut any = false;
    for host in c.suggestions() {
        let hw = fonts.measure(Face::Mono, ink.small, host) + 16.0;
        if cx + hw > x + inner {
            break;
        }
        any = true;
        let chip = Rect::new(cx, y + 8.0, hw, CHIP);
        let hit = Hit::Suggest(host.to_string());
        let fill = if ink.hovered(&hit) { ui.selected } else { ui.field };
        s.boxed(chip, fill, ui.divider, 1.0, CHIP / 2.0);
        text(s, fonts, Face::Mono, ink.small, chip.x + 8.0, chip.y, chip.h, ui.secondary, host.to_string());
        s.hit_area(chip, Target::Connect(hit), format!("Use {host}"));
        cx += hw + 6.0;
    }
    if any { y + 8.0 + CHIP } else { y }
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
        y = para(s, fonts, ink.base, x + 26.0, y, inner - 26.0, head_colour, &p.head(&this));
    } else {
        let size = (ink.base * 15.0 / 13.0).round();
        let lh = (size * 1.4).round();
        for line in wrap(fonts, Face::UiSemibold, size, &p.head(&this), inner) {
            text(s, fonts, Face::UiSemibold, size, x, y, lh, head_colour, line);
            y += lh;
        }
    }
    if let Stage::Code { code, lets_in, answered, peer_said_yes, peer, .. } = &p.stage {
        // The code, a box a digit.
        y = look::code(s, fonts, ui, Rect::new(x, y + 12.0, inner, 0.0), code) + 12.0;
        y = para(s, fonts, ink.small, x, y, inner, ui.muted, lets_in) + 10.0;
        if answered.is_none() {
            let bw = button(s, ink, fonts, x, y, "They match", "They match", Hit::Answer(true), true);
            button(s, ink, fonts, x + bw + 8.0, y, "They don't", "They don't", Hit::Answer(false), false);
            y += BUTTON;
            // Under the answers, so they never move under a click as it comes.
            if *peer_said_yes {
                y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.running, &format!("{peer} says they match."));
            }
        }
    } else {
        if let (Stage::Waiting, PairKind::Window, true) = (&p.stage, &p.kind, w.connect.window_for_networks()) {
            let hint = "On the other device, open Yori and add this one from Waiting nearby, or run yori pair \
                        --nearby there.";
            y = para(s, fonts, ink.small, x + 26.0, y, inner - 26.0, ui.label, hint);
        }
        y += 12.0;
        let (label, name) = match (&p.stage, &p.kind) {
            (Stage::Waiting, PairKind::Window) => ("Stop", "Stop"),
            (Stage::Waiting, _) => ("Cancel", "Cancel"),
            _ => ("Close", "Close"),
        };
        button(s, ink, fonts, x, y, label, name, Hit::Answer(false), false);
        y += BUTTON;
    }
    if let Some(note) = &p.note {
        y = para(s, fonts, ink.small, x, y + 8.0, inner, ui.label, note);
    }
    y
}

/// Advanced: a device key, its address and a name, and Add. Where it ends.
#[allow(clippy::too_many_arguments)] // a part of the card: where, and what
fn advanced_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, x: f32, y: f32, inner: f32) -> f32 {
    let ui = &ink.look.theme.ui;
    let c = &w.connect;
    let line_h = ink.line_h();
    let mut y = heading(s, ink, fonts, x, y, "By its device key", None);
    let about = "Already running Yori there, and it lets this machine in (yori trust add there, with this \
                 machine's yori key): this machine dials it by its key from now on.";
    y = para(s, fonts, ink.small, x, y, inner, ui.muted, about) + 8.0;
    y = field(s, ink, fonts, w, FieldId::Key, x, y, inner, "as yori key prints it there", true);
    y += 10.0;
    y = field(s, ink, fonts, w, FieldId::KeyAddress, x, y, inner, "build.example.com:4710", true);
    y += 10.0;
    y = field(s, ink, fonts, w, FieldId::KeyName, x, y, inner, "optional: after its host", false);
    y += 16.0;
    let bw = button_w(fonts, ink, "Add");
    button(s, ink, fonts, x + inner - bw, y, "Add", "Add device", Hit::AddKey, true);
    link(s, ink, fonts, x, y + (BUTTON - line_h) / 2.0, line_h, "Back", Hit::Back);
    y += BUTTON;
    if let Some(why) = &c.refused {
        y = para(s, fonts, ink.small, x, y + 10.0, inner, ui.needs_you_text, why);
    }
    match &c.added {
        Some(a) => {
            let (t, colour) = match a {
                Added::Adding => ("Adding it…".to_string(), ui.label),
                Added::Done(t) => (format!("Added: {t}."), ui.running),
                Added::Failed(t) => (format!("Not added: {t}"), ui.needs_you_text),
            };
            para(s, fonts, ink.small, x, y + 10.0, inner, colour, &t)
        }
        None => y,
    }
}
