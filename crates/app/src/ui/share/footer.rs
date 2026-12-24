//! The Share dialog's footer line, broken into lines with its link to the
//! session's history. Its own module as the one sentence of the dialog with
//! a link in it.

use super::hit::Hit;
use super::text;
use crate::language::Shown;
use crate::language::messages::sharing;
use crate::model::layout::Rect;
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// A word of the sentence, or a part of one where the link starts or ends.
pub(super) struct Piece {
    words: Shown,
    /// How wide it is, and with the space after it.
    width: f32,
    with_space: f32,
    /// It is of the link ("session's history").
    link: bool,
    /// Nothing stands between it and the piece before.
    joined: bool,
}

/// The footer's sentence, broken into lines at most `width` wide, a piece
/// joined to the one before kept beside it. A piece wider than a line is
/// never cut.
pub(super) fn footer_lines(look: &Look, fonts: &mut Fonts, size: f32, width: f32) -> Vec<Vec<Piece>> {
    let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
    let mut used = 0.0;
    for piece in pieces(&look.show(sharing::footer(sharing::footer_link())), fonts, size) {
        let line = lines.last_mut().expect("one line at least");
        if used + piece.width > width && !line.is_empty() && !piece.joined {
            lines.push(Vec::new());
            used = 0.0;
        }
        used += piece.with_space;
        lines.last_mut().expect("one line at least").push(piece);
    }
    lines
}

/// `sentence`'s words, cut where its link starts and ends.
fn pieces(sentence: &Shown, fonts: &mut Fonts, size: f32) -> Vec<Piece> {
    let link = sentence.first_value().unwrap_or_default();
    let mut ends: Vec<usize> = sentence.text().match_indices(' ').map(|(at, _)| at + 1).collect();
    ends.extend([link.start, link.end, sentence.text().len()]);
    ends.sort_unstable();
    ends.dedup();
    let mut start = 0;
    let mut parts = Vec::new();
    for end in ends.into_iter().filter(|end| *end > 0) {
        parts.push(start..end);
        start = end;
    }
    let trimmed = parts.iter().map(|part| sentence.text()[part.clone()].trim_end().to_string()).collect();
    let words = sentence.split(trimmed).into_iter();
    words
        .zip(parts)
        .map(|(words, part)| Piece {
            width: fonts.measure(Face::Ui, size, words.text()),
            with_space: fonts.measure(Face::Ui, size, &sentence.text()[part.clone()]),
            link: link.contains(&part.start),
            joined: part.start > 0 && !sentence.text()[..part.start].ends_with(' '),
            words,
        })
        .collect()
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
        let mut at = x;
        let links: Vec<bool> = line.iter().map(|piece| piece.link).collect();
        for (i, piece) in line.into_iter().enumerate() {
            let colour = if piece.link { link_colour } else { ui.muted };
            text(s, fonts, Face::Ui, size, at, y, height, colour, piece.words);
            if piece.link {
                // Its space underlined too where the link goes on after it.
                let on = links.get(i + 1) == Some(&true);
                let w = if on { piece.with_space } else { piece.width };
                // Underlined, as a link is: the accent, the text's colour hovered.
                s.rect(Rect::new(at, y + height - 3.0, w, 1.0), colour.with_alpha(0.6), 0.0);
                let around = Rect::new(at - 1.0, y - 3.0, w + 2.0, height + 6.0);
                s.hit_area(around, target.clone(), look.show(sharing::open_history()));
            }
            at += piece.with_space;
        }
        y += height;
    }
    y
}

#[cfg(test)]
mod tests;
