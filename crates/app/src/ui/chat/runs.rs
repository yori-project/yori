//! Words in runs of their own style (a device's name, its fingerprint in
//! mono) laid out over lines at most a width wide, at spaces, as the
//! canvas sets a card's words or a line between messages; a word wider
//! than a line is broken where it must, never cut short.

use super::super::canvas::{Canvas, Type};
use crate::model::chat::words::{Run, Style};

/// How each style of run is set.
#[derive(Clone, Copy)]
pub(super) struct Set {
    pub plain: Type,
    pub strong: Type,
    pub mono: Type,
    pub link: Type,
}

impl Set {
    /// Every style set as `ty`.
    pub fn one(ty: Type) -> Set {
        Set { plain: ty, strong: ty, mono: ty, link: ty }
    }

    fn of(&self, style: Style) -> Type {
        match style {
            Style::Plain => self.plain,
            Style::Strong => self.strong,
            Style::Mono => self.mono,
            Style::Link => self.link,
        }
    }
}

/// A piece of a line: where it starts along it, how it's set, its words,
/// and which of the runs laid out it is of.
pub(super) type Piece = (f32, Type, String, usize);

/// A line: its pieces, and how wide it is.
pub(super) type Line = (Vec<Piece>, f32);

/// Runs laid out: each line's pieces (where each starts, how it's set,
/// its words) and how wide each line is.
pub(super) struct Laid {
    pub lines: Vec<Line>,
}

impl Laid {
    /// How many lines.
    pub fn count(&self) -> usize {
        self.lines.len().max(1)
    }

    /// The widest line.
    pub fn width(&self) -> f32 {
        self.lines.iter().map(|(_, w)| *w).fold(0.0, f32::max)
    }
}

/// `runs` laid out over lines at most `width` wide.
pub(super) fn lay(c: &mut Canvas, runs: &[Run], set: &Set, width: f32) -> Laid {
    let mut lines = vec![(Vec::new(), 0.0)];
    for (n, run) in runs.iter().enumerate() {
        let ty = set.of(run.style);
        for (i, part) in run.text.split('\n').enumerate() {
            if i > 0 {
                lines.push((Vec::new(), 0.0));
            }
            for word in words(part) {
                place(c, &mut lines, (ty, word, n), width);
            }
        }
    }
    Laid { lines }
}

/// `text`'s words, each with the spaces after it.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        if *b == b' ' && bytes.get(i + 1).is_some_and(|n| *n != b' ') {
            out.push(&text[start..=i]);
            start = i + 1;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Put `word` at the end of the last line, or on a new one when it doesn't
/// fit (a word wider than a line over as many as it needs).
fn place(c: &mut Canvas, lines: &mut Vec<Line>, (ty, word, n): (Type, &str, usize), width: f32) {
    let w = c.measure(ty, word.trim_end());
    let at = lines.last().map_or(0.0, |(_, x)| *x);
    if at > 0.0 && at + w > width {
        lines.push((Vec::new(), 0.0));
    }
    let pieces = if w > width {
        super::super::share::wrap(c.fonts, ty.face, ty.size, word, width)
    } else {
        vec![word.to_string()]
    };
    for (i, piece) in pieces.into_iter().enumerate() {
        if i > 0 {
            lines.push((Vec::new(), 0.0));
        }
        let (line, x) = lines.last_mut().expect("never empty");
        let pw = c.measure(ty, &piece);
        line.push((*x, ty, piece, n));
        *x += pw;
    }
}

/// Where each line of laid-out runs goes along its row.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Align {
    /// From `x`.
    Left,
    /// Centred on `x`.
    Centre,
}

/// Draw `laid` from `(x, y)`, each line `line_h` tall.
pub(super) fn draw(c: &mut Canvas, laid: &Laid, (x, y): (f32, f32), line_h: f32, align: Align) {
    for (i, (pieces, w)) in laid.lines.iter().enumerate() {
        let start = match align {
            Align::Left => x,
            Align::Centre => x - w / 2.0,
        };
        let row_y = y + i as f32 * line_h;
        for (at, ty, text, _) in pieces {
            let row = crate::model::layout::Rect::new((start + at).round(), row_y, 0.0, line_h);
            c.text(row, *ty, text.trim_end().to_string());
        }
    }
}
