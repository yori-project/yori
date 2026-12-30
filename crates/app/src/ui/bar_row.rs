//! Horizontal slots for layout pieces and controls shared by every bar.
use super::canvas::Canvas;
use super::scene::Target;
use super::{logo, panebar};
use crate::model::blocks::LayoutPiece as Piece;
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;

const BUTTON: f32 = 26.;
const COMMANDS: [Command; 3] = [Command::CloseWindow, Command::MinimizeWindow, Command::MaximizeWindow];

pub(super) fn width(piece: Piece) -> f32 {
    match piece {
        Piece::Logo | Piece::Collapse => BUTTON,
        Piece::WindowButtons => BUTTON * COMMANDS.len() as f32,
        _ => 0.,
    }
}

/// Measured widths include each piece's trailing gap. Spacers have no
/// minimum. Never give an overflowing button a hit outside its block.
pub(super) fn slots(row: Rect, pieces: &[Piece], measure: impl Fn(Piece) -> f32) -> Vec<(Piece, Rect)> {
    let used: f32 = pieces.iter().map(|&piece| measure(piece)).sum();
    let count = pieces.iter().filter(|&&p| p == Piece::Spacer).count();
    let space = (row.w - used).max(0.) / count.max(1) as f32;
    let mut x = row.x;
    let mut slots = Vec::new();
    for &piece in pieces {
        if piece == Piece::Spacer {
            x += space;
            continue;
        }
        let w = measure(piece);
        if w > 0. && x + w <= row.right() + 0.01 {
            slots.push((piece, Rect { x, w, ..row }));
            x += w;
        }
    }
    slots
}

pub(super) fn draw(c: &mut Canvas, piece: Piece, slot: Rect, collapse: Target) {
    if slot.h < BUTTON {
        return;
    }
    let mut at = Rect::new(slot.x, slot.y + (slot.h - BUTTON) / 2., BUTTON, BUTTON);
    match piece {
        Piece::Logo => logo::letter_mark(c.s, c.look, c.fonts, at, c.look.ui_size),
        Piece::Collapse => {
            control(c, at, collapse, Command::ToggleSidebar);
            logo::panel_icon(c.s, at, c.ui().label);
        }
        Piece::WindowButtons => {
            for command in COMMANDS {
                control(c, at, Target::WindowButton(command), command);
                window_icon(c, at, command);
                at.x += BUTTON;
            }
        }
        _ => unreachable!("shared controls only"),
    }
}

fn control(c: &mut Canvas, at: Rect, target: Target, command: Command) {
    if c.look.hover.as_ref() == Some(&target) {
        c.s.rect(at, c.ui().selected, BUTTON / 2.);
    }
    c.s.hit_area(at, target, c.look.show(command.title()));
}

fn window_icon(c: &mut Canvas, at: Rect, command: Command) {
    let colour = c.ui().label;
    let (x, y) = (at.x + BUTTON / 2., at.y + BUTTON / 2.);
    match command {
        Command::CloseWindow => panebar::icons::cross(c.s, x, y, 13., colour),
        Command::MinimizeWindow => c.s.line((x - 5., y + 3.), (x + 5., y + 3.), 1.3, colour),
        Command::MaximizeWindow => c.s.boxed(Rect::new(x - 5., y - 5., 10., 10.), Rgba::default(), colour, 1.3, 1.),
        _ => unreachable!("only the three window commands have buttons"),
    }
}
