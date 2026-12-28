//! Synchronizing an open [`Viewer`] with its inline [`Editor`]: viewport
//! follow, display lines, live syntax highlighting, and save outcomes.

use super::super::highlight;
use super::{Doc, Editor, HIGHLIGHT_MAX, INLINE_HIGHLIGHT_MAX, Shown, Viewer, shown_lines};
use crate::language::Said;
use std::path::{Path, PathBuf};
use yori_client::files::Stamp;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ReadMode {
    Refresh,
    Discard(u64),
}

impl Viewer {
    pub(super) fn refresh_editor(&mut self, doc: &Doc) {
        let previous = self.editor.take();
        if self.read_only || !doc.is_editable() {
            self.left = 0;
            return;
        }
        let Some(raw) = &doc.raw else { return };
        let mut editor = Editor::new(raw, doc.encoding, doc.bom);
        if let Some(old) = previous.filter(|ed| !ed.is_dirty()) {
            editor.restore_selection(&old);
        } else {
            self.left = 0;
        }
        self.editor = Some(editor);
    }

    /// Consent to reload applies only to the edit the user saw.
    pub(crate) fn confirmed(&self, generation: u64) -> bool {
        self.editor.as_ref().is_some_and(|e| e.generation() == generation)
    }

    pub(crate) fn next_read(&mut self) -> Option<ReadMode> {
        let next = self.read_again.take()?;
        if self.saving {
            return None;
        }
        match next {
            ReadMode::Discard(generation) if self.confirmed(generation) => Some(next),
            _ if !self.is_dirty() => Some(ReadMode::Refresh),
            _ => None,
        }
    }

    /// Run an editor operation, synchronizing display lines, syntax spans,
    /// search matches, and scroll position to keep the primary cursor in view.
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut Editor) -> R) -> Option<R> {
        let before_gen = self.editor.as_ref()?.generation();
        let out = f(self.editor.as_mut()?);
        let after_gen = self.editor.as_ref()?.generation();
        if after_gen != before_gen {
            self.highlight_lines = None;
            self.sync_from_editor();
        }
        self.ensure_cursor_visible();
        Some(out)
    }

    /// Keep the primary cursor inside the visible vertical and horizontal viewport.
    pub fn ensure_cursor_visible(&mut self) {
        let Some(ed) = &self.editor else { return };
        let (line, col) = ed.primary_visual();
        self.top = super::viewport::following(line, self.top, self.rows, 0);
        self.left = super::viewport::following(col, self.left, self.cols, 4);
    }

    /// Rebuild `Doc.lines`, `Doc.size`, syntax spans, and find matches after an edit.
    fn sync_from_editor(&mut self) {
        let Some(ed) = &self.editor else { return };
        let raw = ed.text();
        let bytes_len = ed.to_bytes().len() as u64;
        let (lines, long_lines) = shown_lines(&raw);
        let path_for_lang = self.file.as_deref().unwrap_or(Path::new(&self.path));
        let lang = highlight::language_of(path_for_lang);
        self.preview_is_stale();
        if let Shown::Doc(doc) = &mut self.shown {
            doc.lines = lines;
            doc.long_lines = long_lines;
            doc.size = bytes_len;
            doc.raw = Some(raw);
            if let Some(language) = lang {
                if bytes_len <= INLINE_HIGHLIGHT_MAX {
                    if let Some(spans) = highlight::highlight(language, &doc.lines) {
                        doc.spans = spans;
                        doc.language = Some(language.name());
                        doc.plain_why = None;
                    }
                    self.highlight_stale = false;
                } else if bytes_len <= HIGHLIGHT_MAX {
                    self.highlight_stale = true;
                } else {
                    doc.spans.clear();
                    doc.language = None;
                    doc.plain_why = Some(super::doc::too_big_to_highlight());
                    self.highlight_stale = false;
                }
            }
        }
        self.search_again();
    }

    /// Install freshly highlighted spans from a background highlight pass if
    /// the edit generation still matches.
    pub fn take_highlight(&mut self, generation: u64, spans: Vec<Vec<highlight::Span>>, language: &'static str) {
        if self.generation() != generation {
            return;
        }
        if let Shown::Doc(doc) = &mut self.shown {
            doc.spans = spans;
            doc.language = Some(language);
            doc.plain_why = None;
        }
        self.highlight_stale = false;
    }

    /// Record that a save succeeded at `stamp` for `generation`.
    pub fn take_saved(&mut self, file: PathBuf, stamp: Stamp, size: u64, generation: u64) {
        self.saving = false;
        self.save_gen = None;
        // Renamed meanwhile, it was saved by the name it had.
        if !std::mem::take(&mut self.by_old_name.save) {
            self.file = Some(file);
        }
        self.stamp = Some(stamp);
        self.conflict = None;
        if let Shown::Doc(doc) = &mut self.shown {
            doc.size = size;
        }
        if let Some(ed) = &mut self.editor
            && ed.generation() == generation
        {
            ed.mark_saved();
        }
    }

    /// Record that a save failed (`changed_on_disk` sets the conflict banner).
    pub fn take_save_failure(&mut self, why: Said, changed_on_disk: bool) {
        self.by_old_name.save = false;
        self.saving = false;
        self.save_gen = None;
        if changed_on_disk {
            self.conflict = Some(why);
        }
    }
}
