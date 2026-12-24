use super::layout::PaneId;
use super::machines::{MachineId, Place};
use super::viewer::{Editor, Encoding};
use std::path::PathBuf;
use yori_client::TerminalId;
pub mod ownership;
pub mod protocol;
use ownership::{ClipboardTarget, ReviewId};
use protocol::Phase;

pub const MAX_BRIEF: usize = 64 << 10;
pub const MAX_CONTEXT: usize = 16 << 10;
const TRUNCATED: &str = "\n[context truncated]\n";
const TEMPLATE: &str = "Task\n\nNext steps\n\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub pane: PaneId,
    pub place: Place,
    pub terminal: TerminalId,
    pub folder: PathBuf,
}

pub struct Draft {
    review: ReviewId,
    pub generation: u64,
    pub source: Source,
    pub editor: Editor,
    pub notice: Option<String>,
    pub phase: Phase,
    pub agent: Option<String>,
    pub shown: bool,
    pub confirm_close: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    Selection,
    Recent,
    Git,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Card,
    Close,
    Include(Context),
    Copy,
    Agent,
    Start,
    Inspect,
    ShowDestination,
    Review,
    Paste,
    EditorPosition { line: usize, column: usize },
}

impl Draft {
    pub fn new(source: Source, window: super::layout::WindowId, generation: u64) -> Self {
        Self {
            review: ReviewId::new(window, generation),
            source,
            generation,
            editor: Editor::new(TEMPLATE, Encoding::Utf8, false),
            notice: None,
            phase: Phase::Inspecting,
            agent: None,
            shown: true,
            confirm_close: false,
        }
    }

    pub fn has_unsaved_text(&self) -> bool {
        !matches!(self.phase, Phase::Sent(_)) && self.editor.is_dirty() && !self.editor.text().trim().is_empty()
    }

    pub fn machine(&self) -> &MachineId {
        &self.source.place.machine
    }

    pub(crate) fn review_id(&self) -> ReviewId {
        self.review
    }

    pub(crate) fn clipboard_target(&self) -> ClipboardTarget {
        ClipboardTarget { review: self.review, generation: self.generation }
    }

    pub fn insert(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.confirm_close = false;
        let selections = self.editor.selection().ranges().iter().filter(|range| !range.is_empty()).count();
        let separators = selections.saturating_sub(1);
        let selected = self.editor.selection_text().map_or(0, |text| text.len().saturating_sub(separators));
        let room =
            MAX_BRIEF.saturating_sub(self.editor.text().len().saturating_sub(selected)) / self.editor.cursor_count();
        let (clean, cut) = clean_text(text, room);
        self.notice = if cut {
            Some("text was limited to the 64 KiB brief bound".into())
        } else if clean.len() < text.len() {
            Some("terminal control characters were removed".into())
        } else {
            None
        };
        if !clean.is_empty() {
            self.editor.insert_text(&clean);
        }
    }

    pub fn append_context(&mut self, kind: Context, text: &str) -> Result<(), String> {
        let heading = match kind {
            Context::Selection => "Selected terminal text",
            Context::Recent => "Recent terminal text",
            Context::Git => "Git context (last observed)",
        };
        let (context, cut) = clean_text(text, MAX_CONTEXT);
        let context =
            if cut { format!("{}{TRUNCATED}", clean_text(&context, MAX_CONTEXT - TRUNCATED.len()).0) } else { context };
        let addition = format!("\n\n{heading}\n{context}");
        if self.editor.text().len() + addition.len() > MAX_BRIEF {
            return Err("the brief is limited to 64 KiB; remove some text before including more context".into());
        }
        self.editor.move_doc_end(false);
        self.editor.insert_text(&addition);
        self.confirm_close = false;
        self.notice = cut.then(|| "context was limited to 16 KiB; review the truncation marker".into());
        Ok(())
    }
}

fn clean_text(text: &str, limit: usize) -> (String, bool) {
    let mut clean = String::with_capacity(text.len().min(limit));
    for character in text.chars().filter(|character| !character.is_control() || matches!(character, '\n' | '\t')) {
        if clean.len() + character.len_utf8() > limit {
            return (clean, true);
        }
        clean.push(character);
    }
    (clean, false)
}

#[cfg(test)]
mod tests;
