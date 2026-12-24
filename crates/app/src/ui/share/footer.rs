//! The Share dialog's footer line, broken into lines with its link to the
//! session's history. Its own module as the one sentence of the dialog with
//! a link in it.

use super::hit::Hit;
use super::text;
use crate::language::Shown;
use crate::language::messages::sharing;
use crate::model::layout::Rect;
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::wrap::{rows, trimmed};
use crate::ui::text::{Face, Fonts};
use std::ops::Range;

/// A part of a line: the link's words, or those before or after it.
pub(super) struct Piece {
    words: Shown,
    /// Where it starts along the line, and how wide it is.
    x: f32,
    width: f32,
    /// It is of the link ("session's history").
    link: bool,
}

/// The footer's sentence, broken into lines at most `width` wide.
pub(super) fn footer_lines(look: &Look, fonts: &mut Fonts, size: f32, width: f32) -> Vec<Vec<Piece>> {
    lines_of(&look.show(sharing::footer(sharing::footer_link())), fonts, size, width)
}

/// `sentence`'s lines, each cut where its link starts and ends.
fn lines_of(sentence: &Shown, fonts: &mut Fonts, size: f32, width: f32) -> Vec<Vec<Piece>> {
    let text = sentence.text();
    let link = sentence.first_value().unwrap_or_default();
    let mut measure = |part: Range<usize>| fonts.measure(Face::Ui, size, &text[part]);
    let rows = rows(text, |row| measure(trimmed(text, row)) <= width);
    let mut line = |row: Range<usize>| {
        let row = trimmed(text, row);
        let (start, end) = (link.start.clamp(row.start, row.end), link.end.clamp(row.start, row.end));
        let parts = [(row.start..start, false), (start..end, true), (end..row.end, false)];
        let parts = parts.into_iter().filter(|(part, _)| !part.is_empty());
        let piece = |(part, link): (Range<usize>, bool)| Piece {
            x: measure(row.start..part.start),
            width: measure(part.clone()),
            words: sentence.part(part),
            link,
        };
        parts.map(piece).collect()
    };
    rows.into_iter().map(&mut line).collect()
}

/// Draw `lines`, in `size` and each `height` tall, from `(x, y)`: how far
/// down they end.
pub(super) fn draw(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    (x, mut y): (f32, f32),
    (lines, size, height): (Vec<Vec<Piece>>, f32, f32),
) -> f32 {
    let ui = &look.theme.ui;
    let target = Target::Share(Hit::History);
    let link_colour = if look.hover.as_ref() == Some(&target) { ui.text } else { ui.secondary };
    for line in lines {
        for piece in line {
            let at = x + piece.x;
            let colour = if piece.link { link_colour } else { ui.muted };
            text(s, fonts, Face::Ui, size, at, y, height, colour, piece.words);
            if piece.link {
                // Underlined, as a link is: the accent, the text's colour hovered.
                s.rect(Rect::new(at, y + height - 3.0, piece.width, 1.0), colour.with_alpha(0.6), 0.0);
                let around = Rect::new(at - 1.0, y - 3.0, piece.width + 2.0, height + 6.0);
                s.hit_area(around, target.clone(), look.show(sharing::open_history()));
            }
        }
        y += height;
    }
    y
}

#[cfg(test)]
mod tests;
