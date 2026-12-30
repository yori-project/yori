//! Horizontal slots for layout pieces and controls shared by every bar.
use super::canvas::Canvas;
use super::scene::Target;
use super::{logo, panebar};
use crate::language::Said;
use crate::model::blocks::LayoutPiece as Piece;
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::Rect;
pub(super) use crate::model::strip::GAP;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;

const BUTTON: f32 = 26.;
const COMMANDS: [Command; 3] = [Command::CloseWindow, Command::MinimizeWindow, Command::MaximizeWindow];

pub(super) fn width(piece: Piece) -> f32 {
    match piece {
        Piece::Logo | Piece::Collapse => BUTTON,
        Piece::WindowButtons => BUTTON * COMMANDS.len() as f32,
        _ => 0.,
    }
}

/// Reserve a gap only for pieces that are present. When fitting a row
/// allow one extra gap, since there is none beyond the last piece.
pub(super) fn spaced(width: f32) -> f32 {
    if width > 0. { width + GAP } else { 0. }
}

/// Spacers share the room left after the visible pieces and their gaps.
/// Never give an overflowing button a hit outside its block.
pub(super) fn slots(row: Rect, pieces: &[Piece], measure: impl Fn(Piece) -> f32) -> Vec<(Piece, Rect)> {
    let used: f32 = pieces.iter().map(|&piece| spaced(measure(piece))).sum();
    let count = pieces.iter().filter(|&&p| p == Piece::Spacer).count();
    let space = (row.w - (used - GAP).max(0.)).max(0.) / count.max(1) as f32;
    let mut x = row.x;
    let mut slots = Vec::new();
    for &piece in pieces {
        if piece == Piece::Spacer {
            x += space;
            continue;
        }
        let w = measure(piece);
        let left = if slots.is_empty() { x } else { x + GAP };
        if w > 0. && left + w <= row.right() + 0.01 {
            slots.push((piece, Rect { x: left, w, ..row }));
            x = left + w;
        }
    }
    slots
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, piece: Piece, slot: Rect, collapse: Target) {
    if slot.h < BUTTON {
        return;
    }
    let mut at = Rect::new(slot.x, slot.y + (slot.h - BUTTON) / 2., BUTTON, BUTTON);
    match piece {
        Piece::Logo => logo::letter_mark(c.s, c.look, c.fonts, at, c.look.ui_size),
        Piece::Collapse => {
            let label = if collapse == Target::ToggleSidebar {
                let command = Command::ToggleSidebar;
                with_keys(command.title(), w.keymap.label(command))
            } else {
                crate::language::messages::files::collapse_folder().into()
            };
            control(c, at, collapse, label);
            logo::panel_icon(c.s, at, c.ui().label);
        }
        Piece::WindowButtons => {
            for command in COMMANDS {
                control(c, at, Target::WindowButton(command), command.title());
                window_icon(c, at, command);
                at.x += BUTTON;
            }
        }
        _ => unreachable!("shared controls only"),
    }
}

fn control(c: &mut Canvas, at: Rect, target: Target, label: Said) {
    if c.look.hover.as_ref() == Some(&target) {
        c.s.rect(at, c.ui().selected, BUTTON / 2.);
    }
    c.s.hit_area(at, target, c.look.show(label));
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
