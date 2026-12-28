//! A drawn row's text as `Screen::rows` gives it, and the columns each
//! piece of that text is drawn in: what a pane's selection and its find's
//! matches are measured against, so a wide character (two
//! columns, one character) never shifts what is lit.

use super::render::RowView;
use std::ops::Range;
use yori_vt::Width;

impl RowView {
    /// The row's text from column `from`, `cols` columns of it, trailing
    /// blanks trimmed, as `Screen::rows` gives a row.
    pub fn plain(&self, from: usize, cols: usize) -> String {
        let shown = from..from.saturating_add(cols);
        let mut line: String = self.pieces().filter(|p| shown.contains(&p.col)).map(|p| p.text).collect();
        line.truncate(line.trim_end_matches(' ').len());
        line
    }

    /// The row's whole text, trailing blanks and all: as many bytes as
    /// [`RowView::byte_at`] and [`RowView::columns_of`] count.
    pub fn untrimmed(&self) -> String {
        self.pieces().map(|p| p.text).collect()
    }

    /// Where the text drawn at column `col` starts in the row's whole text.
    /// None past its end.
    pub fn byte_at(&self, col: usize) -> Option<usize> {
        let mut at = 0;
        for piece in self.pieces() {
            if col < piece.col + piece.cells {
                return Some(at);
            }
            at += piece.text.len();
        }
        None
    }

    /// The columns the bytes `bytes` of the row's whole text
    /// (`plain(0, …)`) are drawn in: the first, and one past the last.
    /// `None` when the text is shorter than `bytes` begins.
    pub fn columns_of(&self, bytes: Range<usize>) -> Option<(u16, u16)> {
        let mut at = 0;
        let mut from = None;
        let mut to = None;
        for piece in self.pieces() {
            let end = at + piece.text.len();
            if from.is_none() && bytes.start < end {
                from = Some(piece.col);
            }
            if from.is_some() {
                to = Some(piece.col + piece.cells);
            }
            if bytes.end <= end {
                break;
            }
            at = end;
        }
        Some((u16::try_from(from?).ok()?, u16::try_from(to?).ok()?))
    }

    /// The row's cells as text, left to right: the second half of a wide
    /// character is in its first, and a blank (or a combining mark on a
    /// space) is a space.
    fn pieces(&self) -> impl Iterator<Item = Piece<'_>> {
        self.cells.iter().enumerate().filter(|(_, c)| !matches!(c.width, Width::SpacerTail | Width::SpacerHead)).map(
            |(col, cell)| {
                let text = self.cell_text(cell);
                let text = if text.is_empty() || text.starts_with(' ') { " " } else { text };
                let cells = if cell.width == Width::Wide { 2 } else { 1 };
                Piece { col, text, cells }
            },
        )
    }
}

/// One cell's text in a row's text.
struct Piece<'a> {
    col: usize,
    text: &'a str,
    /// The columns it takes.
    cells: usize,
}

#[cfg(test)]
mod tests {
    use crate::model::render::Frame;
    use yori_vt::Screen;

    #[test]
    fn a_wide_character_is_one_piece_of_text_over_two_columns() {
        let mut screen = Screen::new(20, 2).unwrap();
        screen.feed("日本 needle".as_bytes());
        let mut frame = Frame::new();
        frame.update(&mut screen);
        let row = &frame.rows[0];
        let text = row.plain(0, 20);
        assert_eq!(text, "日本 needle");
        let start = text.find("needle").unwrap();
        // Two wide characters and a space: the needle starts in column 5.
        assert_eq!(row.columns_of(start..start + 6), Some((5, 11)));
        assert_eq!(row.columns_of(0..3), Some((0, 2)), "the first wide character takes two columns");
        assert_eq!(row.columns_of(40..42), None);
        assert_eq!(row.plain(5, 3), "nee");
    }
}
