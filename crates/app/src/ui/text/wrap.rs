//! Text broken into lines, by Unicode's rules for where a line may break
//! (UAX #14): between words, and in a language written without spaces
//! between letters, but never before a closing mark. Its own module as the
//! one rule for every line the app breaks.

use super::{Face, Fonts};
use crate::language::Shown;
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

/// A word of more bytes than this is measured a part at a time.
const LONG: usize = 256;

impl Fonts {
    /// `words` in lines at most `width` wide, without the spaces where they
    /// break: none for no words. A word wider than a line goes over as many as
    /// it needs.
    pub fn wrap(&mut self, face: Face, size: f32, words: &Shown, width: f32) -> Vec<Shown> {
        let text = words.text();
        if text.is_empty() {
            return Vec::new();
        }
        let rows = rows(text, |row| self.measure(face, size, text[row].trim_end()) <= width);
        rows.into_iter().map(|row| words.part(trimmed(text, row))).collect()
    }
}

/// `row` of `text` without the space at its end.
pub(crate) fn trimmed(text: &str, row: Range<usize>) -> Range<usize> {
    row.start..row.start + text[row].trim_end().len()
}

/// `text`'s lines, each as many of its words as `fits` says one holds, in
/// order and leaving nothing out: a line has the spaces and the line feed it
/// ends with. One is empty where nothing follows a line feed, and for no text.
pub(crate) fn rows(text: &str, mut fits: impl FnMut(Range<usize>) -> bool) -> Vec<Range<usize>> {
    let mut rows = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        let written = end - usize::from(line.ends_with('\n'));
        let first = rows.len();
        fill(text, start..written, &mut fits, &mut rows);
        match rows[first..].last_mut() {
            Some(last) => last.end = end,
            None => rows.push(start..end),
        }
        start = end;
    }
    if text.is_empty() || text.ends_with('\n') {
        rows.push(start..start);
    }
    rows
}

/// Add the rows of `line`, which has no line feed in it.
fn fill(text: &str, line: Range<usize>, fits: &mut impl FnMut(Range<usize>) -> bool, rows: &mut Vec<Range<usize>>) {
    let breaks: Vec<usize> = breaks(&text[line.clone()]).into_iter().map(|at| line.start + at).collect();
    let mut start = line.start;
    while start < line.end {
        let ahead = &breaks[breaks.partition_point(|at| *at <= start)..];
        let word = start..ahead.first().copied().unwrap_or(line.end);
        // One too long for any line isn't measured whole to find that out.
        let part = (word.len() > LONG).then(|| within_word(text, word.clone(), fits)).filter(|end| *end < word.end);
        let end = part.unwrap_or_else(|| match how_many(ahead, |end| fits(start..end)) {
            0 => within_word(text, word, fits),
            words => ahead[words - 1],
        });
        rows.push(start..end);
        start = end;
    }
}

/// Where a line may end in `text`, in order, its own end the last. Before a
/// slash after a space it may too, as before any path: Unicode would keep it
/// with the word before.
fn breaks(text: &str) -> Vec<usize> {
    let segmenter = LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());
    let by_rule = segmenter.segment_str(text).filter(|at| *at == text.len() || (*at > 0 && !within_a_name(text, *at)));
    let before_paths = text.match_indices(" /").map(|(at, _)| at + 1);
    let mut breaks: Vec<usize> = by_rule.chain(before_paths).collect();
    breaks.sort_unstable();
    breaks.dedup();
    breaks
}

/// `at` is inside a name that must stay whole: one shortened in its middle
/// (`8eac…4a4f`), or an option.
fn within_a_name(text: &str, at: usize) -> bool {
    let (before, after) = text.split_at(at);
    let shortened = before.ends_with('…') && after.starts_with(|c: char| c.is_ascii_alphanumeric());
    shortened || opens_a_word(before)
}

/// `before` ends with the mark a word starts with, as `--json` and `/home`
/// do: Unicode would break after it as after any hyphen or slash.
fn opens_a_word(before: &str) -> bool {
    let word = before.trim_end_matches(['-', '/']);
    word.len() < before.len() && !word.ends_with(char::is_alphanumeric)
}

/// Where a line ends in `word`, which doesn't fit one: after as many of its
/// letters as do, and one at least. It looks at twice as many each time, so a
/// long paste is never gone through for each of its lines.
fn within_word(text: &str, word: Range<usize>, fits: &mut impl FnMut(Range<usize>) -> bool) -> usize {
    let mut letters = text[word.clone()].grapheme_indices(true).map(|(at, letter)| word.start + at + letter.len());
    let mut ends = Vec::new();
    loop {
        let seen = ends.len();
        ends.extend(letters.by_ref().take(seen.max(1)));
        let last = ends[ends.len() - 1];
        if ends.len() == seen || !fits(word.start..last) {
            break;
        }
    }
    ends[ends.partition_point(|end| fits(word.start..*end)).max(1) - 1]
}

/// How many of `ends` a line reaches. It tries twice as far each time before
/// it narrows down, so a long text is never measured whole.
fn how_many(ends: &[usize], mut reaches: impl FnMut(usize) -> bool) -> usize {
    let mut tried = 1;
    while tried < ends.len() && reaches(ends[tried - 1]) {
        tried *= 2;
    }
    ends[..tried.min(ends.len())].partition_point(|end| reaches(*end))
}

#[cfg(test)]
mod tests;
