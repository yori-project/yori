//! A diff's line in its syntax colours: the line's text
//! as drawn, and the runs it is drawn in, each highlighted span in its
//! role's colour (the theme's `[syntax]`, as the file viewer's) and the
//! rest in the card's text colour. The line's tint and its changed words'
//! marks are drawn under it as before.

use crate::model::highlight::Span;
use crate::model::theme::{Rgba, Theme};
use std::ops::Range;

/// The most characters of a line drawn (the rest is cut).
const LINE_CHARS: usize = 400;

/// A line's text as drawn: tabs as four spaces, control characters
/// marked, cut at [`LINE_CHARS`].
pub(super) struct Shown {
    /// What is drawn.
    pub line: String,
    /// Where each byte of the text is in `line` (and its end).
    at: Vec<usize>,
}

impl Shown {
    /// `text` as drawn.
    pub(super) fn of(text: &str) -> Shown {
        let mut line = String::with_capacity(text.len());
        let mut at = Vec::with_capacity(text.len() + 1);
        for (chars, (i, c)) in text.char_indices().enumerate() {
            if chars >= LINE_CHARS {
                break;
            }
            while at.len() <= i {
                at.push(line.len());
            }
            if c == '\t' {
                line.push_str("    ");
            } else if c.is_control() {
                line.push('�');
            } else {
                line.push(c);
            }
        }
        while at.len() <= text.len() {
            at.push(line.len());
        }
        Shown { line, at }
    }

    /// The bytes `start..end` of the text, as a range of what is drawn:
    /// `None` when nothing of them is.
    pub(super) fn range(&self, start: usize, end: usize) -> Option<Range<usize>> {
        let last = self.at.len() - 1;
        let (a, b) = (self.at[start.min(last)], self.at[end.min(last)]);
        (b > a).then_some(a..b)
    }

    /// The runs a highlighted line is drawn in, in order: each of `spans`
    /// in its role's colour, what is between them in `plain`. Runs of
    /// spaces alone are left out.
    pub(super) fn runs(&self, spans: &[Span], theme: &Theme, plain: Rgba) -> Vec<(Range<usize>, Rgba)> {
        let mut runs = Vec::with_capacity(spans.len() * 2 + 1);
        let mut done = 0;
        for span in spans {
            let Some(range) = self.range(span.start, span.end) else { continue };
            // Spans come in order; one that starts before the last ended keeps only its rest.
            let start = range.start.max(done);
            runs.push((done..start, plain));
            runs.push((start..range.end.max(start), theme.syntax_colour(span.role)));
            done = range.end.max(done);
        }
        runs.push((done..self.line.len(), plain));
        runs.retain(|(run, _)| !self.line[run.clone()].trim().is_empty());
        runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::highlight::Role;

    #[test]
    fn a_line_is_drawn_with_tabs_as_spaces_and_its_spans_follow() {
        let shown = Shown::of("\tlet n = 1;");
        assert_eq!(shown.line, "    let n = 1;");
        assert_eq!(shown.range(1, 4), Some(4..7));
        assert_eq!(shown.range(0, 1), Some(0..4), "the tab, as its four spaces");
        let long = Shown::of(&"x".repeat(LINE_CHARS + 50));
        assert_eq!(long.line.len(), LINE_CHARS);
        assert_eq!(long.range(LINE_CHARS + 10, LINE_CHARS + 20), None, "past the cut: not drawn");
    }

    #[test]
    fn each_span_takes_its_roles_colour_and_the_rest_the_plain_one() {
        let theme = Theme::dark();
        let plain = theme.ui.text;
        let shown = Shown::of("\tlet n = 1; // one");
        let span = |start, end, role| Span { start, end, role };
        let spans = [span(1, 4, Role::Keyword), span(9, 10, Role::Number), span(12, 18, Role::Comment)];
        let runs = shown.runs(&spans, &theme, plain);
        let drawn: Vec<(&str, Rgba)> = runs.iter().map(|(r, c)| (&shown.line[r.clone()], *c)).collect();
        assert_eq!(
            drawn,
            [
                ("let", theme.syntax_colour(Role::Keyword)),
                (" n = ", plain),
                ("1", theme.syntax_colour(Role::Number)),
                ("; ", plain),
                ("// one", theme.syntax_colour(Role::Comment)),
            ]
        );
        // A highlighted line with no spans is all in the plain colour.
        assert_eq!(Shown::of("n").runs(&[], &theme, plain), [(0..1, plain)]);
    }
}
