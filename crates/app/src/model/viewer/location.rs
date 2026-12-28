//! A requested position is a viewport destination, never an editing range.
use super::{Viewer, ViewerMode, text_ops::visual_col_of};
use yori_client::OpenFile;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Location {
    first: usize,
    last: usize,
    column: usize,
    cursor: Cursor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Cursor {
    Keep,
    IfUnfocused,
    Move,
}

impl Viewer {
    pub(crate) fn request_location(&mut self, file: &OpenFile, cursor: Cursor) {
        let index = |n: u32| n.saturating_sub(1) as usize;
        self.pending_location = file.line.map(|line| Location {
            first: index(line),
            last: index(file.end_line.unwrap_or(line).max(line)),
            column: index(file.column.unwrap_or(1)),
            cursor,
        });
        self.highlight_lines = None;
        // A line is a line of the source: a preview has none to go to.
        if self.pending_location.is_some() {
            self.set_mode(ViewerMode::Source);
        }
    }

    /// Focus may have moved here while an agent's read was outstanding.
    pub(crate) fn protect_focused_cursor(&mut self) {
        if let Some(location) = &mut self.pending_location
            && location.cursor == Cursor::IfUnfocused
        {
            location.cursor = Cursor::Keep;
        }
    }

    pub(crate) fn apply_location(&mut self) {
        let Some(location) = self.pending_location else { return };
        if self.reading || self.read_again.is_some() {
            return;
        }
        let Some(doc) = self.doc() else { return };
        let end = doc.lines.len().saturating_sub(1);
        let first = location.first.min(end);
        let Some(line) = doc.lines.get(first) else { return };
        let col = visual_col_of(line, location.column);
        self.highlight_lines = Some((first, location.last.min(end)));
        if self.rows == 0 {
            return;
        }
        self.pending_location = None;
        if location.cursor == Cursor::Keep || self.has_pending_edits() {
            return;
        }
        self.top = first.saturating_sub(self.rows / 3);
        self.scroll(0);
        self.left = col.saturating_sub(self.cols / 2);
        self.selection = None;
        if let Some(ed) = &mut self.editor {
            ed.click(first, col, false, false);
        }
    }
}
