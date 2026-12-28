//! The line a program wrote, put back together from the drawn rows the
//! terminal wrapped it over, with the way back from its text to the cells it
//! is drawn in.

use super::Span;
use crate::model::render::RowView;
use std::ops::Range;
use std::sync::Arc;

/// One line of a program's output around a cell of the view.
pub(super) struct LogicalLine<'a> {
    /// Its text, its rows' one after the other.
    pub(super) text: String,
    /// Where the pointed-at cell's text starts in it.
    pointed: usize,
    rows: Vec<RowPart<'a>>,
}

/// A drawn row's part of the line.
struct RowPart<'a> {
    row: u16,
    view: &'a RowView,
    bytes: Range<usize>,
}

impl<'a> LogicalLine<'a> {
    /// The line through cell `at = (col, row)` of `rows`: only the rows it is
    /// wrapped over are read.
    pub(super) fn around(rows: &'a [Arc<RowView>], (col, row): (u16, u16)) -> Option<LogicalLine<'a>> {
        let here = usize::from(row);
        let pointed_in_row = rows.get(here)?.byte_at(usize::from(col))?;
        let first = (0..here).rev().take_while(|&r| rows[r].wraps).last().unwrap_or(here);
        let last = (here..rows.len()).find(|&r| !rows[r].wraps).unwrap_or(rows.len() - 1);
        let mut line = LogicalLine { text: String::new(), pointed: 0, rows: Vec::new() };
        for (r, view) in rows.iter().enumerate().take(last + 1).skip(first) {
            let start = line.text.len();
            line.text.push_str(&view.untrimmed());
            if r == here {
                line.pointed = start + pointed_in_row;
            }
            line.rows.push(RowPart { row: r as u16, view, bytes: start..line.text.len() });
        }
        Some(line)
    }

    /// The bytes of the word pointed at, up to the blanks around it; none on
    /// a blank.
    pub(super) fn word(&self) -> Option<Range<usize>> {
        word_around(&self.text, self.pointed)
    }

    /// The cells `bytes` of the text are drawn in.
    pub(super) fn spans(&self, bytes: Range<usize>) -> Vec<Span> {
        let part = |part: &RowPart| {
            let from = bytes.start.max(part.bytes.start);
            let to = bytes.end.min(part.bytes.end);
            if from >= to {
                return None;
            }
            let in_row = from - part.bytes.start..to - part.bytes.start;
            part.view.columns_of(in_row).map(|(from, to)| Span { row: part.row, from, to })
        };
        self.rows.iter().filter_map(part).collect()
    }
}

/// The bytes of the word of `text` around byte `at`; none when a blank is there.
pub(super) fn word_around(text: &str, at: usize) -> Option<Range<usize>> {
    if text[at..].chars().next()?.is_whitespace() {
        return None;
    }
    let blank_before = text[..at].char_indices().rev().find(|(_, c)| c.is_whitespace());
    let start = blank_before.map_or(0, |(i, blank)| i + blank.len_utf8());
    let end = text[at..].find(char::is_whitespace).map_or(text.len(), |i| at + i);
    Some(start..end)
}
