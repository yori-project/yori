//! A pane's card, and the content area when no pane is open: its border,
//! its bar and what it shows. Its own module as the card every kind of
//! pane is drawn in.

use super::item::Item;
use super::pane_overlays::{ask_card, note_card, prompt_card};
use super::target::Target;
use super::{Frame, Look, Scene, baseline, over, size};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::pane::Pane;
use crate::model::workspace::{Daemon, Geometry, Workspace};
use crate::ui::text::{Face, Fonts};

pub(super) fn empty(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, g: &Geometry) {
    let ui = &look.theme.ui;
    let text = match &w.daemon {
        Daemon::Connecting => "Connecting to the daemon…".to_string(),
        Daemon::Unavailable(why) => why.clone(),
        Daemon::Connected => {
            let key = w.keymap.label(Command::NewTab).unwrap_or_default();
            format!("No tabs open. {key} opens a new terminal.")
        }
    };
    let card = g.pane_area;
    s.boxed(card, ui.pane, ui.border, size::BORDER, look.theme.pane.radius);
    let fitted = fonts.fit(Face::Ui, look.ui_size, &text, card.w - 40.0);
    let tw = fonts.measure(Face::Ui, look.ui_size, &fitted);
    s.items.push(Item::Text {
        x: (card.x + (card.w - tw) / 2.0).round(),
        baseline: baseline(fonts, Face::Ui, look.ui_size, card.y, card.h),
        face: Face::Ui,
        size: look.ui_size,
        spacing: 0.0,
        colour: ui.muted,
        text: fitted,
    });
}

/// Where a pane's card goes, and whether its pane is focused.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    pub(super) rect: Rect,
    pub(super) focused: bool,
}

/// `pane`'s card at `place`: its border and bar, its terminal, its find
/// field, and the notes, asks and questions over it.
pub(super) fn pane_card(s: &mut Scene, fonts: &mut Fonts, f: &Frame, pane: &Pane, place: Place) {
    let (theme, rect) = (f.look.theme, place.rect);
    let ui = &theme.ui;
    let border = if place.focused { over(ui.focus, ui.pane) } else { ui.border };
    s.boxed(rect, ui.pane, border, size::BORDER, theme.pane.radius);
    s.hit_area(rect, Target::Pane(pane.id), "");
    // Its bar, under the bar's own buttons: where the pane is dragged from.
    let bar = Rect::new(rect.x + 1.0, rect.y + 1.0, rect.w - 2.0, theme.pane.bar_height);
    s.hit_area(bar, Target::PaneBar(pane.id), "");

    // The pane bar: `panebar`.
    let dropped = crate::ui::panebar::draw(s, fonts, f, pane, rect);
    s.bars.push((pane.id, dropped.iter().map(|p| p.as_str()).collect()));

    // The terminal, under the bar, with its padding.
    let inner = f.g.terminal_rect(rect);
    terminal(s, fonts, f.look, pane, Place { rect: inner, focused: place.focused });
    // Its find field, while open.
    crate::ui::terminal::find::draw_field(s, f.look, fonts, pane, inner);
    over_terminal(s, fonts, f, pane, inner);
}

/// `pane`'s terminal in `place`, and what an input method is composing.
fn terminal(s: &mut Scene, fonts: &mut Fonts, look: &Look, pane: &Pane, place: Place) {
    use crate::ui::terminal::CursorLook;
    let Place { rect: inner, focused } = place;
    // Solid in every pane of a focused window, someone else driving or
    // not;
    // hollow while the window doesn't have the keyboard. Only the focused
    // pane's blinks.
    let cursor = if !look.focused {
        CursorLook::Hollow
    } else if !focused || look.blink_on {
        CursorLook::Solid
    } else {
        CursorLook::Off
    };
    let drawn = crate::ui::terminal::draw(s, pane, inner, look, fonts, cursor);
    if focused {
        s.cursor = drawn.cursor;
    }
    // What an input method is composing: at the cursor, over the
    // terminal, underlined, and only while this pane drives.
    if let (Some(text), Some(at)) = (pane.marked.as_deref().filter(|_| pane.is_driving()), drawn.cursor) {
        // Within the pane: what doesn't fit right of the cursor is cut.
        let room = (inner.right() - at.x).max(at.w);
        let text = fonts.fit(Face::Mono, look.mono_size, text, room);
        let width = fonts.measure(Face::Mono, look.mono_size, &text).max(at.w);
        marked(s, fonts, look, text, Rect::new(at.x, at.y, width.min(room), at.h));
    }
}

/// What an input method is composing, `text`, on its `fill`, underlined.
fn marked(s: &mut Scene, fonts: &mut Fonts, look: &Look, text: String, fill: Rect) {
    let ui = &look.theme.ui;
    s.rect(fill, ui.pane, 0.0);
    s.items.push(Item::Text {
        x: fill.x,
        baseline: baseline(fonts, Face::Mono, look.mono_size, fill.y, fill.h),
        face: Face::Mono,
        size: look.mono_size,
        spacing: 0.0,
        colour: ui.text,
        text,
    });
    s.rect(Rect::new(fill.x, fill.bottom() - 2.0, fill.w, 1.0), ui.text, 0.0);
}

/// Over `pane`'s terminal at `inner`: a change of control, an ask's end,
/// or keys going nowhere, as a note at its bottom for 3 s (the needs-you
/// note in the needs-you colour); then the driver's card, over it; then
/// a question asked of the pane.
fn over_terminal(s: &mut Scene, fonts: &mut Fonts, f: &Frame, pane: &Pane, inner: Rect) {
    let look = f.look;
    if let Some(note) = pane.announcement() {
        let lines = note_card(s, look, fonts, inner, &note.text, note.short.as_deref(), note.needs_you);
        s.notes.push((pane.id, lines));
    }
    if !pane.askers().is_empty() {
        ask_card(s, f.w, look, fonts, pane, inner);
    }
    if let Some(prompt) = f.w.win().prompt.as_ref().filter(|p| p.pane == Some(pane.id)) {
        prompt_card(s, look, fonts, inner, &prompt.text, &prompt.confirm);
    }
}
