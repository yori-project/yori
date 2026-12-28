//! The logo over the sidebar's rows and the rail's, and the control that
//! collapses and opens the sidebar: in the sidebar, a panel button at its
//! top right, level with the window's buttons; in the rail, the logo's mark itself. Both run
//! `sidebar.toggle` (⌘B), as dragging the sidebar's edge narrow does.

use super::row_look;
use super::scene::{Look, Scene, Target, baseline};
use super::sidebar::{RAIL_CHIP, text, text_size};
use super::text::{Face, Fonts};
use crate::language::Theirs;
use crate::language::messages::sidebar;
use crate::model::blocks;
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::Rect;
use crate::model::sidebar_top;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use std::ops::Range;

/// The sidebar's logo mark.
const MARK: f32 = 32.0;
/// The collapse button at the sidebar's top right.
const BUTTON: f32 = 28.0;

/// The logo's row over the sidebar's rows, big and bold: the mark, a
/// rounded square in the accent with a "y", "yori" beside it; and the
/// collapse button at the sidebar's top right; `rows_span`, where the rows'
/// fills start and end.
pub(super) fn sidebar(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, rows_span: Range<f32>) {
    let Range { start: left, end: right } = rows_span;
    let ui = &look.theme.ui;
    let top = sidebar_top::rows_top(w, &s.places) - sidebar_top::LOGO_ROW;
    let size = (text_size(look) * 20.0 / 13.0).round();
    let mark = Rect::new(left + row_look::INSET, top, MARK, MARK);
    letter_mark(s, look, fonts, mark, size);
    let b = baseline(fonts, Face::UiSemibold, size, mark.y - 2.0, MARK);
    text(s, mark.right() + 10.0, b, Face::UiSemibold, size, ui.text, look.show(Theirs::name("yori")));
    // At the card's top, level with the window's buttons and the tab
    // strip when the chrome floats; else level with the logo.
    let middle = super::chrome::window_buttons_place(look.theme).map_or(top + MARK / 2.0, |(_, middle)| middle);
    let button = Rect::new(right - BUTTON, middle - BUTTON / 2.0, BUTTON, BUTTON);
    if look.hover == Some(Target::ToggleSidebar) {
        s.rect(button, ui.selected, BUTTON / 2.0);
    }
    panel_icon(s, button, ui.label);
    s.hit_area(button, Target::ToggleSidebar, look.show(with_keys(sidebar::collapse(), key(w))));
}

/// The rail's logo: its mark alone, a chip like the rail's icons, level
/// with the panes' top, which opens the sidebar; above it, where the window's buttons are, moves the
/// window.
pub(super) fn rail(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(rail) = s.places.spot(blocks::SIDEBAR) else { return };
    let top = sidebar_top::rows_top(w, &s.places) - sidebar_top::LOGO_ROW;
    s.unnamed_area(Rect { h: top, ..rail.slot }, Target::MoveWindow);
    let mark = Rect::new(rail.content.x, top, RAIL_CHIP, RAIL_CHIP);
    if look.hover == Some(Target::ToggleSidebar) {
        let ring = Rect::new(mark.x - 2.0, mark.y - 2.0, mark.w + 4.0, mark.h + 4.0);
        s.rect(ring, look.theme.ui.selected, 10.0);
    }
    letter_mark(s, look, fonts, mark, text_size(look));
    s.hit_area(mark, Target::ToggleSidebar, look.show(with_keys(sidebar::open(), key(w))));
}

/// The mark: a rounded square in the accent with a "y" of `size`.
fn letter_mark(s: &mut Scene, look: &Look, fonts: &mut Fonts, mark: Rect, size: f32) {
    let ui = &look.theme.ui;
    s.rect(mark, ui.accent, (mark.w * 0.28).round());
    let yw = fonts.measure(Face::UiSemibold, size, "y");
    let b = baseline(fonts, Face::UiSemibold, size, mark.y - mark.h / 16.0, mark.h);
    text(
        s,
        (mark.x + (mark.w - yw) / 2.0).round(),
        b,
        Face::UiSemibold,
        size,
        ui.text_on_accent,
        look.show(Theirs::initials("y")),
    );
}

/// A sidebar's panel, as macOS draws "toggle the sidebar": a rounded
/// window with a line a third of the way in, centred in `at`.
fn panel_icon(s: &mut Scene, at: Rect, colour: Rgba) {
    let stroke = super::files::STROKE;
    let (w, h) = (15.0, 12.0);
    let frame = Rect::new(at.x + (at.w - w) / 2.0, at.y + (at.h - h) / 2.0, w, h);
    s.boxed(frame, Rgba::default(), colour, stroke, 3.0);
    let x = frame.x + 5.0;
    s.line((x, frame.y + 1.0), (x, frame.bottom() - 1.0), stroke, colour);
}

/// The key that toggles the sidebar, as the keymap says it.
fn key(w: &Workspace) -> Option<String> {
    w.keymap.label(Command::ToggleSidebar)
}
