//! Words in runs of their own style (a device's name, its fingerprint in
//! mono) laid out over lines at most a width wide, at spaces, as the
//! canvas sets a card's words or a line between messages; a word wider
//! than a line is broken where it must, never cut short.

use super::super::canvas::{Canvas, Type};
use crate::language::Shown;
use crate::model::chat::words::{Named, Style, Words};
use crate::model::layout::Rect;
use crate::ui::scene::Look;

/// Words in one style.
pub(super) struct Run {
    pub words: Shown,
    pub style: Style,
}

/// `words` in runs: whom they name first set apart, wherever the language
/// puts it.
pub(super) fn runs(look: &Look, words: &Words) -> Vec<Run> {
    let shown = look.show(words.said.clone());
    let (text, first) = (shown.text(), shown.first_value().unwrap_or_default());
    let set: Vec<(&str, Style)> = match &words.named {
        Named::Nobody => vec![(text, Style::Plain)],
        Named::Machine => {
            vec![
                (&text[..first.start], Style::Plain),
                (&text[first.clone()], Style::Strong),
                (&text[first.end..], Style::Plain),
            ]
        }
        Named::Device { key, strong } => {
            let name = if *strong { Style::Strong } else { Style::Plain };
            let at = text[first.clone()].find(key.as_str()).map_or(first.end, |at| first.start + at);
            let after = (at + key.len()).min(first.end);
            vec![
                (&text[..first.start], Style::Plain),
                (&text[first.start..at], name),
                (&text[at..after], Style::Mono),
                (&text[after..], Style::Plain),
            ]
        }
    };
    let set: Vec<(&str, Style)> = set.into_iter().filter(|(part, _)| !part.is_empty()).collect();
    let parts = shown.split(set.iter().map(|(part, _)| part.to_string()).collect());
    parts.into_iter().zip(set).map(|(words, (_, style))| Run { words, style }).collect()
}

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
pub(super) type Piece = (f32, Type, Shown, usize);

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
        let rows: Vec<Vec<&str>> = run.words.text().split('\n').map(words).collect();
        let mut shown = run.words.split(rows.iter().flatten().map(|word| word.to_string()).collect()).into_iter();
        for (i, row) in rows.iter().enumerate() {
            if i > 0 {
                lines.push((Vec::new(), 0.0));
            }
            for word in shown.by_ref().take(row.len()) {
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
fn place(c: &mut Canvas, lines: &mut Vec<Line>, (ty, word, n): (Type, Shown, usize), width: f32) {
    let w = c.measure(ty, word.text().trim_end());
    let at = lines.last().map_or(0.0, |(_, x)| *x);
    if at > 0.0 && at + w > width {
        lines.push((Vec::new(), 0.0));
    }
    let pieces =
        if w > width { super::super::share::wrap_shown(c.fonts, ty.face, ty.size, &word, width) } else { vec![word] };
    for (i, piece) in pieces.into_iter().enumerate() {
        if i > 0 {
            lines.push((Vec::new(), 0.0));
        }
        let (line, x) = lines.last_mut().expect("never empty");
        let pw = c.measure(ty, piece.text());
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
            let row = Rect::new((start + at).round(), row_y, 0.0, line_h);
            c.text(row, *ty, text.clone());
        }
    }
}
