//! What a drawing function draws with: the frame being built, how the
//! window looks, and the fonts that measure and shape its text. One value
//! to pass on, where a function would take the three.

use super::scene::{Item, Look, Scene, baseline};
use super::text::{Face, Fonts};
use crate::language::Shown;
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};
use crate::ui::files::STROKE;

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

    /// `words` in lines at most `width` wide, set in `set`.
    pub fn wrap(&mut self, set: Type, words: &Shown, width: f32) -> Vec<Shown> {
        self.fonts.wrap(set.face, set.size, words, width)
    }
}

/// A tick centred at `(x, y)`.
pub(super) fn tick(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    c.s.line((x - 4.0, y), (x - 1.2, y + 3.0), STROKE, colour);
    c.s.line((x - 1.2, y + 3.0), (x + 4.2, y - 3.2), STROKE, colour);
}

/// The dots a row is dragged by, centred at `(x, y)`.
pub(super) fn grip(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    for dx in [-2.0, 2.0] {
        for dy in [-5.0, 0.0, 5.0] {
            c.s.dot(x + dx, y + dy, 2.3, colour);
        }
    }
}

/// The edge of `at` in dashes of `colour`.
pub(super) fn dashed(c: &mut Canvas, at: Rect, colour: Rgba) {
    const DASH: f32 = 5.0;
    const CORNER: f32 = 12.0;
    let along = |from: f32, to: f32| {
        let n = ((to - from) / (2.0 * DASH)).floor().max(1.0);
        let step = (to - from) / n;
        (0..n as usize).map(move |i| from + step * i as f32 + DASH / 2.0)
    };
    for x in along(at.x + CORNER, at.right() - CORNER) {
        for y in [at.y, at.bottom()] {
            c.s.line((x, y), (x + DASH, y), 1.5, colour);
        }
    }
    for y in along(at.y + CORNER, at.bottom() - CORNER) {
        for x in [at.x, at.right()] {
            c.s.line((x, y), (x, y + DASH), 1.5, colour);
        }
    }
}

/// Where in `area` is nearest to `rect`, which is out of it: nothing to
/// click, on the side it went out at.
fn edge_nearest(rect: Rect, area: Rect) -> Rect {
    let (x, y) = (rect.x.clamp(area.x, area.right()), rect.y.clamp(area.y, area.bottom()));
    Rect::new(x, y, 0.0, 0.0)
}

/// Whatever `draw` draws, only inside `at`; what it makes clickable too.
pub(super) fn clipped<T>(c: &mut Canvas, at: Rect, draw: impl FnOnce(&mut Canvas) -> T) -> T {
    let outer = c.s.clip_now();
    let nothing = Rect::new(at.x, at.y, 0.0, 0.0);
    let inner = outer.map_or(at, |o| crate::ui::scene::clip(at, o).unwrap_or(nothing));
    c.s.items.push(Item::Clip(Some(inner)));
    let from = c.s.hits.len();
    let done = draw(c);
    c.s.items.push(Item::Clip(outer));
    for hit in &mut c.s.hits[from..] {
        hit.rect = crate::ui::scene::clip(hit.rect, inner).unwrap_or_else(|| edge_nearest(hit.rect, inner));
    }
    done
}
