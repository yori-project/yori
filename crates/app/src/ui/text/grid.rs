//! Shape a grapheme in one face and fit all its ink to one grid span.
use super::{FontId, Fonts, RunGlyph};

impl Fonts {
    pub(in crate::ui) fn cluster_font(&mut self, primary: FontId, piece: &str, emoji: bool) -> Option<FontId> {
        let first = piece.chars().next()?;
        let Some(extra) = self.extra(primary) else { return self.font_for(primary, first, emoji) };
        let own = extra.personal;
        if emoji {
            return self.font_for(primary, first, true);
        }
        if self.covers_cluster(primary, piece) {
            return Some(primary);
        }
        self.fallback_cluster(own, piece, first)
    }

    /// Contextual substitutions can produce a missing glyph even after
    /// each isolated cluster passed its coverage probe.
    pub(in crate::ui) fn shape_selected(&mut self, font: FontId, size: f32, text: &str) -> (FontId, Vec<RunGlyph>) {
        let glyphs = self.shape_run(font, size, text);
        if let Some(extra) = self.extra(font)
            && (glyphs.is_empty() || glyphs.iter().any(|g| g.id == 0))
            && let Some(first) = text.chars().next()
        {
            let own = extra.personal;
            let fallback = self.fallback_cluster(own, text, first).unwrap_or(own);
            return (fallback, self.shape_run(fallback, size, text));
        }
        (font, glyphs)
    }

    fn fallback_cluster(&mut self, own: FontId, piece: &str, first: char) -> Option<FontId> {
        if self.covers_cluster(own, piece) {
            return Some(own);
        }
        let bundled = self.shipped_for(own)?;
        if self.covers_cluster(bundled, piece) {
            return Some(bundled);
        }
        let missing = piece.chars().find(|&c| !self.loaded(own).has(c)).unwrap_or(first);
        self.device_fallback(own, missing, false)
    }

    fn covers_cluster(&mut self, id: FontId, text: &str) -> bool {
        if let Some(first) = text.chars().next().filter(|c| c.len_utf8() == text.len()) {
            if let Some(hit) = self.bank.coverage.get(&(id, first)) {
                return *hit;
            }
            let covered = self.renderable(id, text);
            if self.bank.coverage.len() >= 4096 {
                self.bank.coverage.clear()
            }
            self.bank.coverage.insert((id, first), covered);
            return covered;
        }
        self.renderable(id, text)
    }

    fn renderable(&mut self, id: FontId, text: &str) -> bool {
        let glyphs = self.shape_run(id, 16., text);
        if glyphs.is_empty() || glyphs.iter().any(|g| g.id == 0) {
            return false;
        }
        if !self.extra(id).is_some_and(|f| f.local) || text.chars().all(char::is_whitespace) {
            return true;
        }
        glyphs.iter().all(|g| self.horizontal_ink(id, g.id).is_some())
    }

    fn horizontal_ink(&mut self, id: FontId, glyph: u16) -> Option<(f32, f32)> {
        if let Some(bounds) = self.bank.bounds.get(&(id, glyph)) {
            return *bounds;
        }
        let outline = |fonts: &mut Self| {
            let f = fonts.fonts.get(id.0).or_else(|| fonts.bank.faces.get(&id).map(|e| &e.loaded))?;
            let mut scaler = fonts.scaler.builder(f.font()).size(64.).hint(false).normalized_coords(&f.coords).build();
            Some(scaler.scale_outline(glyph).map(|o| {
                let b = o.bounds();
                (b.min.x / 64., b.max.x / 64.)
            }))
        };
        let bounds = if self.extra(id).is_some_and(|e| e.local) { self.guarded(id, outline) } else { outline(self) }?;
        if self.bank.bounds.len() >= 4096 {
            self.bank.bounds.clear();
        }
        self.bank.bounds.insert((id, glyph), bounds);
        bounds
    }

    /// Return a common scale and origin. A mark shares the pen and the
    /// transformation of its base even when its own advance is zero.
    pub(in crate::ui) fn fit_cluster(&mut self, id: FontId, glyphs: &[RunGlyph], size: f32, room: f32) -> (f32, f32) {
        let (mut pen, mut left, mut right) = (0f32, 0f32, 0f32);
        for g in glyphs {
            if let Some((a, b)) = self.horizontal_ink(id, g.id) {
                left = left.min(pen + g.dx + a * size);
                right = right.max(pen + g.dx + b * size);
            }
            pen += g.advance;
        }
        let width = right.max(pen) - left;
        let scale = if width > room { room / width } else { 1. };
        (scale, (room - width * scale) / 2. - left * scale)
    }

    pub(in crate::ui) fn line_advance(&self, face: super::Face, size: f32, default: f32) -> f32 {
        let (scale, line) = self.ui_type(face);
        (size * scale * line.unwrap_or(default)).round()
    }
}
