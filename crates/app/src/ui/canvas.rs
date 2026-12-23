//! What a drawing function draws with: the frame being built, how the
//! window looks, and the fonts that measure and shape its text. One value
//! to pass on, where a function would take the three.

use super::scene::{Item, Look, Scene, baseline};
use super::text::{Face, Fonts};
use crate::language::Shown;
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};

/// The frame, the look and the fonts of one draw.
pub(super) struct Canvas<'a, 'l> {
    /// The frame being built.
    pub s: &'a mut Scene,
    /// How the window looks, and what the pointer is over.
    pub look: &'a Look<'l>,
    /// The fonts.
    pub fonts: &'a mut Fonts,
}

/// How a run of text is set.
#[derive(Clone, Copy)]
pub(super) struct Type {
    /// Its face.
    pub face: Face,
    /// Its size.
    pub size: f32,
    /// Its colour.
    pub colour: Rgba,
}

impl<'a> Canvas<'a, '_> {
    /// The theme's colours for the app's own surfaces, borrowed apart
    /// from the canvas so drawing goes on while they are held.
    pub fn ui(&self) -> &'a UiColours {
        &self.look.theme.ui
    }

    /// `text` from the left edge of `row`, centred in its height: where
    /// it ends.
    pub fn text(&mut self, row: Rect, set: Type, text: impl Into<Shown>) -> f32 {
        let text = text.into();
        let end = row.x + self.measure(set, text.text());
        self.s.items.push(Item::Text {
            x: row.x,
            baseline: baseline(self.fonts, set.face, set.size, row.y, row.h),
            face: set.face,
            size: set.size,
            spacing: 0.0,
            colour: set.colour,
            text,
        });
        end
    }

    /// As [`Canvas::text`], cut to fit the width of `row`.
    pub fn fitted(&mut self, row: Rect, set: Type, text: &str) -> f32 {
        let shown = self.fit(set, text, row.w.max(0.0));
        self.text(row, set, shown)
    }

    /// As [`Canvas::fitted`], for words that keep where they came from.
    pub fn fitted_shown(&mut self, row: Rect, set: Type, words: Shown) -> f32 {
        let shown = self.fonts.fit_shown(set.face, set.size, words, row.w.max(0.0));
        self.text(row, set, shown)
    }

    /// How wide `text` is, set in `set`.
    pub fn measure(&mut self, set: Type, text: &str) -> f32 {
        self.fonts.measure(set.face, set.size, text)
    }

    /// `text` cut to fit `max`, set in `set`.
    pub fn fit(&mut self, set: Type, text: &str, max: f32) -> String {
        self.fonts.fit(set.face, set.size, text, max)
    }

    /// `text` wrapped into lines at most `width` wide at spaces, set in `set`.
    pub fn wrap(&mut self, set: Type, text: &str, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in text.split(' ') {
            let tried = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && self.measure(set, &tried) > width {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = tried;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines.into_iter().map(|l| self.fit(set, &l, width)).collect()
    }
}
