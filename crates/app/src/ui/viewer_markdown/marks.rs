//! The find's matches in a Markdown preview: marked under the words they are
//! in, wherever those were wrapped to.

use super::super::text::Face;
use super::MdCtx;
use crate::model::layout::Rect;
use std::ops::Range;

/// A piece of one of the document's texts, where it is laid out.
#[derive(Clone, Copy)]
pub(super) struct Piece<'a> {
    pub(super) text: &'a str,
    /// Which of the document's texts it is of, and where it starts there.
    pub(super) of: (usize, usize),
    pub(super) face: Face,
    pub(super) size: f32,
    /// Where its first character is, and its line's top and height.
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) line_h: f32,
    /// Where what is drawn of it is cut.
    pub(super) right: f32,
}

impl MdCtx<'_, '_> {
    /// Which text is laid out now, and on to the next.
    pub(super) fn next_text(&mut self) -> usize {
        let Some(finding) = &mut self.find else { return 0 };
        finding.text += 1;
        finding.text - 1
    }

    /// Go past the texts of a code block's `lines`, the first at `top`, each
    /// `line_h` tall: which is its first.
    pub(super) fn pass_code_texts(&mut self, lines: usize, (top, line_h): (f32, f32)) -> usize {
        let Some(finding) = &mut self.find else { return 0 };
        let first = finding.text;
        finding.text += lines;
        let current = finding.find.current.and_then(|c| finding.find.matches.get(c));
        if let Some(m) = current.filter(|m| (first..finding.text).contains(&m.line)) {
            finding.current_y = Some(top + (m.line - first) as f32 * line_h);
        }
        first
    }

    /// Mark the matches in `piece`, noting where the current one is; drawn
    /// only where it is in view.
    pub(super) fn mark_matches(&mut self, piece: Piece<'_>) {
        for (part, current) in self.matches_in(&piece) {
            if current && let Some(finding) = &mut self.find {
                finding.current_y.get_or_insert(piece.y);
            }
            if piece.y + piece.line_h <= self.view.y || piece.y >= self.view.bottom() {
                continue;
            }
            let from = self.fonts.measure(piece.face, piece.size, &piece.text[..part.start]);
            let width = self.fonts.measure(piece.face, piece.size, &piece.text[part]);
            let x = piece.x + from;
            if x >= piece.right {
                continue;
            }
            let at = Rect::new(x, piece.y, width.clamp(2.0, (piece.right - x).max(2.0)), piece.line_h);
            let alpha = if current { 0.55 } else { 0.25 };
            self.s.rect(at, self.look.theme.ui.accent.with_alpha(alpha), 2.0);
        }
    }

    /// The parts of `piece` in a match, and whether it is the current one.
    fn matches_in(&self, piece: &Piece<'_>) -> Vec<(Range<usize>, bool)> {
        let Some(finding) = &self.find else { return Vec::new() };
        let (line, start) = piece.of;
        let end = start + piece.text.len();
        let on_line = finding.find.on_line(line).map(|i| (&finding.find.matches[i], finding.find.current == Some(i)));
        on_line
            .filter(|(m, _)| m.start < end && m.end > start)
            .map(|(m, current)| (m.start.max(start) - start..m.end.min(end) - start, current))
            .collect()
    }
}
