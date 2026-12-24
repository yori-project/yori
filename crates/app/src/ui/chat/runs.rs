//! Words in runs of their own style (a device's name, its fingerprint in
//! mono) laid out over lines at most a width wide, as the
//! canvas sets a card's words or a line between messages.

use super::super::canvas::{Canvas, Type};
use crate::language::Shown;
use crate::model::chat::words::{Style, Words};
use crate::model::layout::Rect;
use crate::ui::scene::Look;
use crate::ui::text::wrap::{rows, trimmed};
use std::ops::Range;

/// Words in one style.
pub(super) struct Run {
    pub words: Shown,
    pub style: Style,
}

/// `words` in runs, what they set apart in its style wherever the language
/// puts it.
pub(super) fn runs(look: &Look, words: &Words) -> Vec<Run> {
    set_apart(&look.show(words.said.clone()), words.strong, &words.keys)
}

/// `shown` in runs: its first value strong, if `strong`, and each of `keys`
/// in mono.
fn set_apart(shown: &Shown, strong: bool, keys: &[String]) -> Vec<Run> {
    let name = if strong { shown.first_value().unwrap_or_default() } else { 0..0 };
    let text = shown.text();
    let mut set = Vec::new();
    with_keys(&mut set, &text[..name.start], Style::Plain, keys);
    with_keys(&mut set, &text[name.clone()], Style::Strong, keys);
    with_keys(&mut set, &text[name.end..], Style::Plain, keys);
    let parts = shown.split(set.iter().map(|(part, _)| part.to_string()).collect());
    parts.into_iter().zip(set).map(|(words, (_, style))| Run { words, style }).collect()
}

/// `text` in `style`, each of `keys` in it in mono, added to `set`.
fn with_keys<'a>(set: &mut Vec<(&'a str, Style)>, mut text: &'a str, style: Style, keys: &[String]) {
    let first_key = |text: &str| keys.iter().filter_map(|key| Some((text.find(key.as_str())?, key.len()))).min();
    while let Some((at, len)) = first_key(text) {
        set.extend([(&text[..at], style), (&text[at..at + len], Style::Mono)]);
        text = &text[at + len..];
    }
    set.push((text, style));
    set.retain(|(part, _)| !part.is_empty());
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
    let text: String = runs.iter().map(|run| run.words.text()).collect();
    let mut end = 0;
    let places: Vec<(Range<usize>, Type)> = runs
        .iter()
        .map(|run| {
            let start = end;
            end += run.words.text().len();
            (start..end, set.of(run.style))
        })
        .collect();
    let rows = rows(&text, |row| {
        let within = within(&places, trimmed(&text, row));
        within.into_iter().map(|(_, ty, part)| c.measure(ty, &text[part])).sum::<f32>() <= width
    });
    let mut line = |row: Range<usize>| {
        let mut x = 0.0;
        let mut pieces = Vec::new();
        for (n, ty, part) in within(&places, trimmed(&text, row)) {
            let start = places[n].0.start;
            let words = runs[n].words.part(part.start - start..part.end - start);
            let from = x;
            x += c.measure(ty, &text[part]);
            pieces.push((from, ty, words, n));
        }
        (pieces, x)
    };
    Laid { lines: rows.into_iter().map(&mut line).collect() }
}

/// What of `row` each run it reaches has: which run, how it's set, and where.
fn within(places: &[(Range<usize>, Type)], row: Range<usize>) -> Vec<(usize, Type, Range<usize>)> {
    let part = |at: &Range<usize>| at.start.max(row.start)..at.end.min(row.end);
    let runs = places.iter().enumerate().map(|(n, (at, ty))| (n, *ty, part(at)));
    runs.filter(|(_, _, part)| !part.is_empty()).collect()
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
            c.text(row, *ty, text.trim_end());
        }
    }
}

#[cfg(test)]
mod tests;
