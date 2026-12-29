//! Text shaped with ligatures off, cut into clusters a font is chosen for,
//! measured, fitted with an ellipsis and rasterised. Its own module as the
//! work every drawn string goes through.

use super::emoji::{emoji_by_default, is_emoji};
use super::glyphs::{Mask, RunGlyph, Shaped, TextGlyph};
use super::{Face, FontId, Fonts};
use crate::language::Shown;
use crate::model::columns::columns;
use std::sync::Arc;

impl Fonts {
    /// `text` in `face` at `size`, shaped with ligatures off (each cell is
    /// one character, as the program meant), with `spacing` added after
    /// each glyph. In the UI's faces that is only when every letter has
    /// capitals: letters without them (kana, kanji) stay as close as they are
    /// written. In the monospace face it puts letters on their cells, so it is
    /// always added. A character `face` lacks is drawn from a fallback font
    /// ([`Fonts::font_for`]), in a run of its own. Text with a character
    /// not answered yet is [`Shaped::provisional`]: not kept, so it is
    /// shaped again on a later frame.
    pub fn shape(&mut self, face: Face, size: f32, spacing: f32, text: &str) -> Arc<Shaped> {
        let primary = self.face(face);
        let (scale, _) = self.ui_type(face);
        let size = size * scale;
        let spacing = letter_spacing(face, spacing, text);
        let key = (primary, scale.to_bits(), size.to_bits(), spacing.to_bits(), text.to_string());
        if let Some(s) = self.shaped.get(&key) {
            return s.clone();
        }
        let deferred = self.deferred;
        let mut shaped = Shaped::default();
        let mut x = 0.0;
        for (font, range) in self.runs(primary, text) {
            let piece = &text[range];
            let Some(font) = font else {
                // Room for it, so little moves when it is drawn.
                x += columns(piece) as f32 * size / 2.0 + spacing;
                continue;
            };
            // A symbol from a fallback font (`⌘`, `⇧`, `↩`) is drawn as tall
            // as this face's capitals, not at its own font's proportions.
            let k = if font != primary && piece.chars().all(is_symbol) {
                self.symbol_scale(primary, font, piece)
            } else {
                1.0
            };
            let (font, glyphs) = self.shape_selected(font, size * k, piece);
            for g in glyphs {
                shaped.glyphs.push(TextGlyph { font, id: g.id, x: x + g.dx, y: g.dy, scale: k * scale });
                x += g.advance + spacing;
            }
        }
        shaped.width = (x - spacing).max(0.0);
        shaped.provisional = self.deferred != deferred;
        let shaped = Arc::new(shaped);
        if !shaped.provisional {
            if self.shaped.len() > 4096 {
                self.shaped.clear();
            }
            self.shaped.insert(key, shaped.clone());
        }
        shaped
    }

    /// `text` in runs of one font each: `None` for characters whose font
    /// isn't known yet.
    fn runs(&mut self, primary: FontId, text: &str) -> Vec<(Option<FontId>, std::ops::Range<usize>)> {
        let mut runs: Vec<(Option<FontId>, std::ops::Range<usize>)> = Vec::new();
        for cluster in clusters(text) {
            let piece = &text[cluster.clone()];
            let Some(first) = piece.chars().next() else { continue };
            let font = self.cluster_font(primary, piece, is_emoji(piece, emoji_by_default(first)));
            match runs.last_mut() {
                Some((f, range)) if *f == font => range.end = cluster.end,
                _ => runs.push((font, cluster)),
            }
        }
        runs
    }

    /// How much to enlarge `piece`, symbols drawn from `font` in place of
    /// `primary`, so its tallest glyph's ink is as tall as `primary`'s
    /// capitals: between 1 (never smaller) and 1.6. Colour (emoji) fonts
    /// and a primary that doesn't say its capitals' height: 1.
    fn symbol_scale(&mut self, primary: FontId, font: FontId, piece: &str) -> f32 {
        let p = self.loaded(primary);
        let f = self.loaded(font);
        if f.colour || p.cap_height <= 0.0 {
            return 1.0;
        }
        let cap = p.cap_height / p.upem;
        let ids: Vec<u16> = self.shape_run(font, 64.0, piece).iter().map(|g| g.id).collect();
        let mut tallest: f32 = 0.0;
        for id in ids {
            let ink = match self.inks.get(&(font, id)) {
                Some(ink) => *ink,
                None => {
                    let f = &self.fonts[font.0];
                    let fr = swash::FontRef { data: (*f.data).as_ref(), offset: f.offset, key: f.key };
                    let mut scaler = self.scaler.builder(fr).size(64.0).normalized_coords(&f.coords).build();
                    let ink = scaler
                        .scale_outline(id)
                        .map(|o| {
                            let b = o.bounds();
                            (b.max.y - b.min.y).abs() / 64.0
                        })
                        .unwrap_or(0.0);
                    if self.inks.len() > 4096 {
                        self.inks.clear();
                    }
                    self.inks.insert((font, id), ink);
                    ink
                }
            };
            tallest = tallest.max(ink);
        }
        if tallest <= 0.0 { 1.0 } else { (cap / tallest).clamp(1.0, 1.6) }
    }

    /// `text` in `font` at `size`, shaped with ligatures off, glyph by glyph.
    pub fn shape_run(&mut self, font: FontId, size: f32, text: &str) -> Vec<RunGlyph> {
        if self.extra(font).is_some_and(|e| e.local) {
            let start = std::time::Instant::now();
            let glyphs = self.guarded(font, |fonts| Some(fonts.run(font, size, text))).unwrap_or_default();
            let elapsed = start.elapsed();
            #[cfg(test)]
            let elapsed = elapsed + self.bank.shape_delay;
            if elapsed > std::time::Duration::from_millis(50) && self.slow_shape(font) {
                return vec![];
            }
            return glyphs;
        }
        self.run(font, size, text)
    }

    fn run(&mut self, font: FontId, size: f32, text: &str) -> Vec<RunGlyph> {
        let mut buffer = harfrust::Buffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let script = buffer.script();
        let direction = buffer.direction();
        let loaded = self.fonts.get(font.0).unwrap_or_else(|| &self.bank.faces[&font].loaded);
        let at = self.plans.iter().position(|(f, s, p)| *f == font && *s == script && p.direction() == direction);
        let at = match at {
            Some(i) => i,
            None => {
                if self.plans.len() > 64 {
                    self.plans.clear();
                }
                let plan = harfrust::ShapePlan::new(&loaded.shaper, direction, script, None, &self.features);
                self.plans.push((font, script, plan));
                self.plans.len() - 1
            }
        };
        let shaper = harfrust::ShaperFont::new(&loaded.shaper);
        let k = size / loaded.upem;
        let mut out = Vec::with_capacity(text.len());
        let options = harfrust::ShapeOptions::new().features(&self.features).plan(Some(&self.plans[at].2));
        if harfrust::shape(&shaper, &mut buffer, options).is_ok() {
            for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
                out.push(RunGlyph {
                    id: u16::try_from(info.glyph_id).unwrap_or(0),
                    cluster: info.cluster,
                    dx: pos.x_offset as f32 * k,
                    dy: -(pos.y_offset as f32) * k,
                    advance: pos.x_advance as f32 * k,
                });
            }
        }
        out
    }

    /// How wide `text` is in `face` at `size`.
    pub fn measure(&mut self, face: Face, size: f32, text: &str) -> f32 {
        self.shape(face, size, 0.0, text).width
    }

    /// [`Fonts::measure`], with `spacing` between its letters.
    pub fn measure_spaced(&mut self, face: Face, size: f32, spacing: f32, text: &str) -> f32 {
        self.shape(face, size, spacing, text).width
    }

    /// [`Fonts::fit_shown`], for words drawn with `spacing` between their
    /// letters. Each cut is measured as it would be drawn: one that leaves
    /// only capitals is spaced though the whole isn't.
    pub fn fit_spaced(&mut self, face: Face, (size, spacing): (f32, f32), words: Shown, max: f32) -> Shown {
        let cut = cut_to_fit(words.text(), |text| self.measure_spaced(face, size, spacing, text) <= max);
        words.cut_to(cut)
    }

    /// `text` cut to fit `max` pixels, with an ellipsis when cut.
    pub fn fit(&mut self, face: Face, size: f32, text: &str, max: f32) -> String {
        cut_to_fit(text, |text| self.measure(face, size, text) <= max)
    }

    /// [`fit`](Fonts::fit), keeping where the words came from.
    pub fn fit_shown(&mut self, face: Face, size: f32, words: Shown, max: f32) -> Shown {
        let cut = self.fit(face, size, words.text(), max);
        words.cut_to(cut)
    }

    /// [`Fonts::fit_shown`], cutting what `words` put in first ahead of the
    /// rest: a name gives way to what is said of it.
    pub fn fit_first_value(&mut self, face: Face, size: f32, words: Shown, max: f32) -> Shown {
        let Some(value) = words.values().first().cloned() else { return self.fit_shown(face, size, words, max) };
        let text = words.text().to_string();
        let (before, after) = (&text[..value.start], &text[value.end..]);
        let cut = cut_to_fit(&text[value], |name| self.measure(face, size, &format!("{before}{name}{after}")) <= max);
        let shorter = words.cut_to(format!("{before}{cut}{after}"));
        self.fit_shown(face, size, shorter, max)
    }

    /// `text`'s end, as much as fits `max` pixels after an ellipsis when
    /// cut (a field typed in shows where its caret is), and at least its
    /// last character: found by halving, as [`Fonts::fit`] does, so a long
    /// paste costs a few shapings, not one a character.
    pub fn fit_tail(&mut self, face: Face, size: f32, text: &str, max: f32) -> String {
        if self.measure(face, size, text) <= max {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        // How many of the last characters are kept: at least one.
        let (mut lo, mut hi) = (1, chars.len().saturating_sub(1).max(1));
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let candidate = format!("…{}", chars[chars.len() - mid..].iter().collect::<String>());
            if self.measure(face, size, &candidate) <= max {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        format!("…{}", chars[chars.len() - lo..].iter().collect::<String>())
    }

    /// The terminal cell for the mono face at `size` with `line_height`:
    /// the advance of `0`, and the line, each rounded to whole pixels.
    pub fn cell(&mut self, size: f32, line_height: f32) -> (f32, f32) {
        let w = self.measure(Face::Mono, size, "0").round().max(1.0);
        (w, (size * line_height).round().max(1.0))
    }

    /// Rasterise glyph `id` of `font` at `size` device pixels: in colour
    /// when the font has a colour glyph for it.
    pub fn rasterise(&mut self, font: FontId, id: u16, size: f32) -> Option<Mask> {
        let local = self.extra(font).is_some_and(|e| e.local);
        if local {
            return self.guarded(font, |fonts| fonts.pixels(font, id, size)).flatten();
        }
        self.pixels(font, id, size)?
    }

    fn pixels(&mut self, font: FontId, id: u16, size: f32) -> Option<Option<Mask>> {
        use swash::scale::{Source, StrikeWith};
        let local = self.extra(font).is_some_and(|e| e.local);
        let f = self.fonts.get(font.0).or_else(|| self.bank.faces.get(&font).map(|e| &e.loaded))?;
        let mut scaler = self.scaler.builder(f.font()).size(size).hint(!local).normalized_coords(&f.coords).build();
        if local {
            let Some(outline) = scaler.scale_outline(id) else { return Some(None) };
            let b = outline.bounds();
            let within = |a: f32, b: f32| (0.0..=512.).contains(&(b.ceil() - a.floor()));
            if !within(b.min.x, b.max.x) || !within(b.min.y, b.max.y) {
                return None;
            }
        }
        let sources = [Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline];
        let image = swash::scale::Render::new(if local { &sources[2..] } else { &sources })
            .format(swash::zeno::Format::Alpha)
            .render(&mut scaler, id);
        Some(image.map(|image| {
            let colour = image.content == swash::scale::image::Content::Color;
            Mask {
                left: image.placement.left,
                top: image.placement.top,
                width: image.placement.width,
                height: image.placement.height,
                colour,
                data: image.data,
            }
        }))
    }
}

/// `text`, or as much of its start as `fits` with an ellipsis after it.
fn cut_to_fit(text: &str, mut fits: impl FnMut(&str) -> bool) -> String {
    if fits(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        if fits(&candidate) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return String::new();
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}

/// `c` is a symbol: no letter, space, or mark of East Asian writing, whose
/// size is part of how it is written.
fn is_symbol(c: char) -> bool {
    let east_asian = matches!(c as u32, 0x3000..=0x30FF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF);
    !c.is_alphanumeric() && !c.is_whitespace() && !east_asian
}

/// `c` is no letter, or one with a capital.
fn has_a_case(c: char) -> bool {
    !c.is_alphabetic() || c.is_uppercase() || c.is_lowercase()
}

/// `text` cut where its font may change, as byte ranges: each character
/// with the marks, selectors, skin tones and tags after it and what an
/// emoji joins on to it (ZWJ), and a flag's two letters together.
pub(in crate::ui) fn clusters(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    // The last character was a joiner; the last cluster is a flag's first letter.
    let (mut joined, mut half_flag) = (false, false);
    for (at, c) in text.char_indices() {
        let n = c as u32;
        let mark = matches!(n,
            0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F | 0x200D | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0xE0100..=0xE01EF);
        let regional = matches!(n, 0x1F1E6..=0x1F1FF);
        let pairs = regional && half_flag;
        match out.last_mut() {
            Some(last) if mark || joined || pairs => last.end = at + c.len_utf8(),
            _ => out.push(at..at + c.len_utf8()),
        }
        half_flag = regional && !pairs && !joined;
        joined = n == 0x200D;
    }
    out
}

fn letter_spacing(face: Face, spacing: f32, text: &str) -> f32 {
    if matches!(face, Face::Mono | Face::Bound(_, super::font_set::Role::Mono)) || text.chars().all(has_a_case) {
        spacing
    } else {
        0.
    }
}
