//! Add a machine from anywhere's first step (the board
//! `AddMachineAnywhere`): the list's "Not nearby" section that leads to
//! it, and the paste step: what to run on the other machine, then the
//! `y1:` address it shows, typed or pasted and read as it is typed, and
//! Pair once it reads as one.

use super::pieces::{Ink, button, button_w, disabled_button, heading, link, mono_lines, para, text};
use super::run_there::{RunThere, run_there};
use super::{BUTTON, Hit, look};
use crate::language::messages::connect;
use crate::language::{Said, Theirs};
use crate::model::connect::FieldId;
use crate::model::connect::anywhere::{ADDRESS_START, PAIR_ANYWHERE_COMMAND};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Scene, Target, over};
use crate::ui::text::{Face, Fonts};

/// A line of the address field.
const LINE: f32 = 18.0;
/// The address field's lines shown: what's typed past them scrolls up.
const LINES: usize = 2;
/// Where a step's words start, after its number.
const STEP_INDENT: f32 = 34.0;
/// A step's number's circle.
const NUMBER: f32 = 22.0;

/// How long the other machine's window waits, as its daemon opens it.
const WINDOW_MINUTES: u32 = 5;

/// The list's "Not nearby": a machine anywhere, through its relay, and
/// Pair; or, while this machine has no relay, why not, and no Pair. Where it
/// ends.
pub(super) fn not_nearby(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: Rect, unavailable: Option<Said>) -> f32 {
    let ui = &ink.look.theme.ui;
    let y = heading(s, ink, fonts, at.x, at.y, &ink.show(connect::not_nearby()), None) + 6.0;
    let under = s.items.len();
    let pair = unavailable.is_none().then(|| ink.show(connect::pair()));
    let bw = pair.as_ref().map_or(0.0, |pair| button_w(fonts, ink, pair));
    let room = at.w - bw - 12.0;
    let title = fonts.fit_shown(Face::UiSemibold, ink.base, ink.show(connect::from_anywhere()), room);
    text(s, fonts, Face::UiSemibold, ink.base, at.x, y + 6.0, 20.0, ui.text, title);
    let how = unavailable.unwrap_or_else(|| connect::from_anywhere_about(Theirs::code(ADDRESS_START)).into());
    let bottom = para(s, fonts, ink.small, at.x, y + 26.0, room, ui.label, &ink.show(how)) + 6.0;
    let by = y + ((bottom - y - BUTTON) / 2.0).round();
    if let Some(pair) = pair {
        let name = ink.show(connect::from_anywhere());
        button(s, ink, fonts, at.x + at.w - bw, by, &pair, &name, Hit::ToPaste, true);
    }
    look::section(s, ui, under, Rect::new(at.x, y, at.w, bottom - y));
    bottom
}

/// The paste step: its two numbered steps, then "Or let it add this one"
/// and Pair. Where it ends.
pub(super) fn paste_view(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let said = RunThere {
        command: PAIR_ANYWHERE_COMMAND,
        after: ink.show(connect::waits_there(Theirs::number(WINDOW_MINUTES), Theirs::code(ADDRESS_START))),
        copied: w.connect.anywhere.copied.as_deref() == Some(PAIR_ANYWHERE_COMMAND),
    };
    let y = step_card(s, ink, fonts, (at, 1), |s, fonts, body| run_there(s, ink, fonts, body, &said));
    let next = Rect::new(at.x, y + 24.0, at.w, 0.0);
    let y = step_card(s, ink, fonts, (next, 2), |s, fonts, body| address_field(s, w, ink, fonts, body));
    foot(s, w, ink, fonts, Rect::new(at.x, y + 22.0, at.w, 0.0))
}

/// A numbered step on a soft card of its own, from `at`'s top, its words
/// drawn by `body` beside its number. Where it ends.
fn step_card(
    s: &mut Scene,
    ink: &Ink,
    fonts: &mut Fonts,
    (at, n): (Rect, u8),
    body: impl FnOnce(&mut Scene, &mut Fonts, Rect) -> f32,
) -> f32 {
    let ui = &ink.look.theme.ui;
    let under = s.items.len();
    let top = at.y + 8.0;
    s.rect(Rect::new(at.x, top, NUMBER, NUMBER), over(ui.text.with_alpha(0.12), ui.dialog), NUMBER / 2.0);
    let digit = ink.show(Theirs::number(n));
    let dx = at.x + ((NUMBER - fonts.measure(Face::UiSemibold, ink.small, digit.text())) / 2.0).round();
    text(s, fonts, Face::UiSemibold, ink.small, dx, top, NUMBER, ui.text, digit);
    let bottom = body(s, fonts, Rect::new(at.x + STEP_INDENT, top, at.w - STEP_INDENT, 0.0)) + 8.0;
    look::section(s, ui, under, Rect::new(at.x, at.y, at.w, bottom - at.y));
    bottom
}

/// "Paste the address it shows": the field, two lines high, its border
/// amber while what's typed isn't a `y1:` address, and its help under it.
/// Where it ends.
fn address_field(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let ui = &ink.look.theme.ui;
    let (c, id) = (&w.connect, FieldId::AnywhereAddress);
    let size = (ink.base * 14.0 / 13.0).round();
    text(s, fonts, Face::UiSemibold, size, at.x, at.y, 20.0, ui.text, ink.show(id.label()));
    let help = c.address_help();
    let editing = c.editing == Some(id);
    let border = match (help.warns, editing) {
        (true, _) => ui.needs_you,
        (false, true) => ui.accent,
        (false, false) => ui.dialog_border,
    };
    let field = Rect::new(at.x, at.y + 28.0, at.w, LINES as f32 * LINE + 18.0);
    s.boxed(field, ui.field, border, 1.0, 10.0);
    typed_lines(s, w, ink, fonts, field);
    s.hit_area(field, Target::Connect(Hit::Field(id)), ink.show(id.label()));
    let colour = if help.warns { ui.needs_you_text } else { ui.label };
    para(s, fonts, ink.small, at.x, field.bottom() + 8.0, at.w, colour, &ink.show(help.text))
}

/// What's typed in the address field `field`, its last [`LINES`] lines
/// (or the placeholder), and the caret after it while it has the keyboard.
fn typed_lines(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, field: Rect) {
    let ui = &ink.look.theme.ui;
    let id = FieldId::AnywhereAddress;
    let typed = w.connect.field(id);
    let (x, top, room) = (field.x + 11.0, field.y + 9.0, field.w - 22.0);
    if typed.is_empty() {
        text(
            s,
            fonts,
            Face::Mono,
            ink.small,
            x,
            top,
            LINE,
            ui.label,
            ink.show(Theirs::address("y1:…@relay.example.org")),
        );
    }
    let lines = mono_lines(fonts, ink.small, &ink.show(Theirs::typed(typed)), room);
    let shown = &lines[lines.len().saturating_sub(LINES)..];
    for (i, line) in shown.iter().enumerate() {
        text(s, fonts, Face::Mono, ink.small, x, top + i as f32 * LINE, LINE, ui.text, line.clone());
    }
    if w.connect.editing == Some(id) && ink.look.focused {
        let last = shown.last().map_or(0.0, |l| fonts.measure(Face::Mono, ink.small, l.text()));
        let row = shown.len().saturating_sub(1) as f32;
        s.rect(Rect::new((x + last + 1.0).round(), top + row * LINE + 2.0, 1.5, LINE - 4.0), ui.accent, 0.0);
    }
}

/// "Or let it add this one", and Pair: pressable once what's typed reads
/// as a `y1:` address. Where it ends.
fn foot(s: &mut Scene, w: &Workspace, ink: &Ink, fonts: &mut Fonts, at: Rect) -> f32 {
    let line_h = ink.line_h();
    if !w.machines.remote_only {
        link(
            s,
            ink,
            fonts,
            at.x,
            at.y + (BUTTON - line_h) / 2.0,
            line_h,
            &ink.show(connect::let_it()),
            Hit::OpenWindow,
        );
    }
    let pair = ink.show(connect::pair());
    let bx = at.x + at.w - button_w(fonts, ink, &pair);
    if w.connect.address_reads() {
        button(s, ink, fonts, bx, at.y, &pair, &pair, Hit::PairAnywhere, true);
    } else {
        disabled_button(s, ink, fonts, (bx, at.y), &pair);
    }
    at.y + BUTTON
}
