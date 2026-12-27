//! The sidebar in the picture: a machine, a pin, a folder and a file, the one
//! being set up with its buttons as when the pointer is over it.

use super::super::controls::{Shades, faded, set, text};
use super::buttons::{self, Style, Tier};
use super::{DIMMED, Shot, window};
use crate::model::layout::Rect;
use crate::model::quick_actions::Surface;
use crate::ui::canvas::Canvas;
use crate::ui::files::{file_icon, folder_icon, pin_icon};
use crate::ui::scene::screen;
use crate::ui::text::Face;

const ROW: f32 = 28.0;
/// How many buttons a row shows before its dots.
const INLINE: usize = 4;

/// Draw it in `at`, going on under its foot.
pub(super) fn draw(c: &mut Canvas, shot: Shot, at: Rect) {
    let ui = c.ui();
    let card = at.inset(0.0, 0.0, -24.0, 0.0);
    c.s.rect(card, window::card(c), 18.0);
    let row = |i: usize| Rect::new(at.x + 6.0, at.y + 10.0 + i as f32 * ROW, at.w - 12.0, ROW);
    let machine = row(0);
    if shot.surface == Surface::Machine {
        let shades = Shades::of(ui);
        window::spotlight(c, machine, shades.hover, 10.0);
        draw_machine_entry(c, machine);
        row_buttons(c, shot, machine);
    } else {
        faded(c, DIMMED, |c| draw_machine_entry(c, machine));
    }
    for (i, surface) in [Surface::Pin, Surface::Folder, Surface::File].into_iter().enumerate() {
        if surface == shot.surface {
            let shades = Shades::of(ui);
            window::spotlight(c, row(i + 1), shades.hover, 10.0);
            entry(c, surface, row(i + 1));
            row_buttons(c, shot, row(i + 1));
        } else {
            faded(c, DIMMED, |c| entry(c, surface, row(i + 1)));
        }
    }
}

fn draw_machine_entry(c: &mut Canvas, machine: Rect) {
    let ui = c.ui();
    screen(c.s, machine.x + 8.0, machine.y + 8.0, 12.0, ui.label);
    let bold = set(c, Face::UiSemibold, 13.0, ui.secondary);
    text(c, machine.inset(0.0, 4.0, 0.0, 31.0), bold, "studio");
}

fn entry(c: &mut Canvas, surface: Surface, at: Rect) {
    let ui = c.ui();
    let (indent, name) = match surface {
        Surface::Folder => (24.0, "src"),
        Surface::File => (42.0, "main.rs"),
        _ => (8.0, "api"),
    };
    let (x, y) = (at.x + indent, at.y + 8.0);
    match surface {
        Surface::Folder => folder_icon(c.s, x, y, 12.0, ui.label),
        Surface::File => file_icon(c.s, x, y, 12.0, ui.label),
        _ => pin_icon(c.s, x, y, 12.0, false, ui.label),
    }
    let set = set(c, Face::UiMedium, 13.0, ui.secondary);
    text(c, at.inset(0.0, 4.0, 0.0, indent + 21.0), set, name);
}

fn row_buttons(c: &mut Canvas, shot: Shot, at: Rect) {
    let lit = Shades::of(c.ui()).lift;
    let style = Style { size: (23.0, 22.0), group: 32.0, icon: 14.0, gap: 1.0, radius: 7.0, lit };
    let list = shot.all.items(shot.surface, None);
    let shown = &list[..list.len().min(INLINE)];
    let width = |placed| if shot.all.is_group(placed) { style.group } else { style.size.0 } + style.gap;
    let more = list.len() > INLINE;
    let whole = shown.iter().map(width).sum::<f32>() + if more { style.size.0 } else { 0.0 };
    let (mut x, y) = (at.right() - 4.0 - whole, at.y + 3.0);
    for placed in shown {
        let w = width(placed);
        buttons::one(c, shot, style, (placed, Tier::Icons), Rect::new(x, y, w - style.gap, style.size.1));
        x += w;
    }
    if more {
        buttons::dots(c, style, Rect::new(x, y, style.size.0, style.size.1));
    }
}
