//! What a viewer needs done to its text off the window's thread: coloured
//! again after an edit, or its preview made.

use super::super::super::highlight::Span;
use super::super::super::layout::PaneId;
use super::super::super::viewer::{Preview, PreviewAsk};
use super::super::Workspace;
use super::super::effect::Effect;
use std::path::PathBuf;

/// One viewer's work, for the client thread's blocking threads.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewerWork {
    /// The viewer's pane.
    pub pane: PaneId,
    /// What to do.
    pub job: ViewerJob,
}

/// What a viewer needs done to its text.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewerJob {
    /// Colour an edited file too large to colour at each key.
    Highlight {
        /// Path used to resolve the language grammar.
        path: PathBuf,
        /// Display lines to highlight.
        lines: Vec<String>,
        /// Editor generation snapshot being highlighted.
        generation: u64,
    },
    /// Make its preview.
    Preview(PreviewAsk),
}

/// What came of a [`ViewerWork`].
#[derive(Debug, Clone, PartialEq)]
pub struct ViewerWorkDone {
    /// The viewer's pane.
    pub pane: PaneId,
    /// What it gave.
    pub made: ViewerMade,
}

/// What a viewer's text was made into.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewerMade {
    /// Its colours.
    Highlighted {
        /// Edit generation snapshot highlighted.
        generation: u64,
        /// Syntax spans per line.
        spans: Vec<Vec<Span>>,
        /// Highlighted language name.
        language: &'static str,
    },
    /// Its preview, or why it can't have one.
    Previewed {
        /// Which text of the viewer it is of.
        version: u64,
        /// The preview.
        preview: Preview,
    },
}

impl Workspace {
    /// Queue a background highlight pass for `pane` if its spans are stale.
    pub fn maybe_highlight_viewer(&mut self, pane: PaneId) {
        let Some(v) = self.viewers.get_mut(&pane) else { return };
        if !v.highlight_stale {
            return;
        }
        let generation = v.generation();
        let path = v.file.clone().unwrap_or_else(|| PathBuf::from(&v.path));
        let Some(lines) = v.doc().map(|d| d.lines.clone()) else { return };
        v.highlight_stale = false;
        let job = ViewerJob::Highlight { path, lines, generation };
        self.effects.push(Effect::ViewerWork(ViewerWork { pane, job }));
    }

    /// Queue the preview of each viewer in view whose text changed since its
    /// was made, or that is looked at closer than it was made for.
    pub fn render_shown_previews(&mut self) {
        for pane in &self.presentation.visible_viewers {
            let Some(ask) = self.viewers.get_mut(pane).and_then(|v| v.next_preview()) else { continue };
            self.effects.push(Effect::ViewerWork(ViewerWork { pane: *pane, job: ViewerJob::Preview(ask) }));
        }
    }

    /// Work on a viewer's text finished.
    pub fn on_viewer_work(&mut self, done: ViewerWorkDone) {
        let Some(v) = self.viewers.get_mut(&done.pane) else { return };
        match done.made {
            ViewerMade::Highlighted { generation, spans, language } => v.take_highlight(generation, spans, language),
            ViewerMade::Previewed { version, preview } => v.take_preview(version, preview),
        }
    }
}
