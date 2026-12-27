//! Lossless multi-cursor inline editor state backed by `ropey::Rope`.
//!
//! Editing operations live in [`super::edits`] and cursor motions in
//! [`super::motions`].

use super::doc::Encoding;
use super::history::History;
use super::motions::{line_content, line_content_len, pos_to_line_col};
use super::selection::MultiSelection;
use super::text_ops::{LineEnding, char_col_of, encode_bytes, normalize_for_buffer, visual_col_of};
use ropey::Rope;

/// Lossless multi-cursor editor state for one open text file.
#[derive(Debug, Clone, PartialEq)]
pub struct Editor {
    pub(super) rope: Rope,
    pub(super) selection: MultiSelection,
    pub(super) history: History,
    /// Text encoding preserved when saving.
    pub encoding: Encoding,
    /// Whether the original file began with a byte-order mark.
    pub bom: bool,
    /// Line-ending style preserved when saving.
    pub line_ending: LineEnding,
    /// Whether the original file ended with a trailing newline.
    pub trailing_newline: bool,
    /// Active IME preedit string drawn at every caret without mutating the rope.
    pub marked: Option<String>,
    /// Incremented on every text mutation (for highlighting, find, and save sync).
    generation: u64,
}

impl Editor {
    /// Build an editable buffer from decoded text and its lossless file metadata.
    pub fn new(text: &str, encoding: Encoding, bom: bool) -> Self {
        let (normalized, line_ending, trailing_newline) = normalize_for_buffer(text);
        Self {
            rope: Rope::from_str(&normalized),
            selection: MultiSelection::caret(0),
            history: History::new(),
            encoding,
            bom,
            line_ending,
            trailing_newline,
            marked: None,
            generation: 0,
        }
    }

    /// A disk refresh starts fresh undo history. Map both ends of each
    /// range by character column so edits on earlier lines don't move it.
    pub(super) fn restore_selection(&mut self, previous: &Self) {
        let restore = |offset| {
            let (line, col) = pos_to_line_col(&previous.rope, offset);
            let line = line.min(self.line_count() - 1);
            self.rope.line_to_char(line) + col.min(line_content_len(&self.rope, line))
        };
        let mut selection = previous.selection.clone();
        selection.map_each(|r| super::CursorRange { anchor: restore(r.anchor), head: restore(r.head), ..r });
        self.selection = selection;
        self.marked.clone_from(&previous.marked);
    }

    /// Whether the buffer differs from disk.
    pub fn is_dirty(&self) -> bool {
        self.history.is_dirty()
    }

    /// Mark the current buffer state as saved on disk.
    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
    }

    /// Monotonic edit generation counter.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn bump_generation(&mut self) {
        self.generation += 1;
    }

    /// Total number of lines in the buffer (at least 1).
    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    /// Number of active cursors.
    pub fn cursor_count(&self) -> usize {
        self.selection.ranges().len()
    }

    /// All active cursor ranges in char offsets.
    pub fn selection(&self) -> &MultiSelection {
        &self.selection
    }

    /// Visual `(line, vis_col)` of the primary cursor's caret.
    pub fn primary_visual(&self) -> (usize, usize) {
        self.offset_to_visual(self.selection.primary().head)
    }

    /// Visual `(line, vis_col)` for every active caret (with whether it is primary).
    pub fn carets_visual(&self) -> Vec<(usize, usize, bool)> {
        let primary = self.selection.primary_index();
        self.selection
            .ranges()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let (line, col) = self.offset_to_visual(r.head);
                (line, col, i == primary)
            })
            .collect()
    }

    /// Visual selection highlight segments `(from_col, to_col)` on `line_idx`.
    pub fn selection_spans_on_line(&self, line_idx: usize) -> Vec<(usize, usize)> {
        if line_idx >= self.rope.len_lines() {
            return Vec::new();
        }
        let line_start = self.rope.line_to_char(line_idx);
        let content_len = line_content_len(&self.rope, line_idx);
        let line_end = line_start + content_len;
        let text = line_content(&self.rope, line_idx);
        let vis_end = visual_col_of(&text, content_len);
        let mut out = Vec::new();
        for r in self.selection.ranges() {
            if r.is_empty() || r.end() <= line_start || r.start() > line_end {
                continue;
            }
            let from_vis = if r.start() <= line_start { 0 } else { visual_col_of(&text, r.start() - line_start) };
            let to_vis = if r.end() > line_end { vis_end + 1 } else { visual_col_of(&text, r.end() - line_start) };
            if to_vis > from_vis {
                out.push((from_vis, to_vis));
            }
        }
        out
    }

    /// Convert a char offset in the rope to visual `(line, vis_col)`.
    pub fn offset_to_visual(&self, pos: usize) -> (usize, usize) {
        let (line, col) = pos_to_line_col(&self.rope, pos);
        (line, visual_col_of(&line_content(&self.rope, line), col))
    }

    /// Convert visual `(line, vis_col)` to a char offset in the rope.
    pub fn offset_at_visual(&self, line: usize, vis_col: usize) -> usize {
        let line = line.min(self.rope.len_lines().saturating_sub(1));
        let text = line_content(&self.rope, line);
        self.rope.line_to_char(line) + char_col_of(&text, vis_col)
    }

    /// Serialize the current buffer losslessly back to disk bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let text = self.rope.to_string();
        encode_bytes(&text, self.encoding, self.bom, self.line_ending, self.trailing_newline)
    }

    /// Raw UTF-8 text of the buffer (normalized to `\n`, without trailing newline).
    pub fn text(&self) -> String {
        self.rope.to_string()
    }
}
