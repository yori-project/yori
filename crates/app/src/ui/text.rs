//! Fonts and text: shaped with harfrust, rasterised with swash, installed
//! fonts found with fontdb.
//!
//! The app bundles its fonts (D32 and THIRD_PARTY_NOTICES.md). Any installed
//! monospace family can be chosen for terminals (`terminal_font`). A character the
//! terminal's font lacks comes from the installed fonts: the first that
//! has it, colour emoji fonts first for emoji, then those made for the
//! region the language is written in, symbol fonts and every other (each
//! looked at once, its answer kept). UI text (the
//! sidebar, the strip, menus, hints) falls back the same way, character
//! by character: a symbol IBM Plex Sans lacks (`⌘`, `✳`) is drawn from
//! the first installed font that has it. Ligatures are off: each cell is
//! one character, as the program meant.

use crate::language::FontRegion;
use crate::model::ui_font::UiFont;
pub use emoji::is_emoji;
pub use fallback::LOOKUPS;
pub use glyphs::{Mask, RunGlyph, Shaped, TextGlyph};
pub use index::Index;
pub use installed::Installed;
pub use mono::MonoFaces;
pub(in crate::ui) use mono::query_mono;
pub(in crate::ui) use mono::read_now;
use reader::Reader;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// One loaded font, by number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontId(pub usize);

/// Which face a run of UI text is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// The UI's regular weight (400).
    Ui,
    /// The UI's medium weight (500).
    UiMedium,
    /// The UI's semibold weight (600).
    UiSemibold,
    /// The terminal's regular face.
    Mono,
    /// A deferred run, with its node's set.
    Bound(u64, font_set::Role),
}

mod bundled;
mod emoji;
mod fallback;
mod font_set;
pub(in crate::ui) use font_set::{Active, Guard, Set};
mod glyphs;
mod index;
mod installed;
mod mono;
mod reader;
mod region;
mod shape;
pub(crate) mod wrap;

/// The family the bundled terminal font has.
pub use crate::model::look::fonts::BUNDLED_MONO;

/// A variable font's weight axis.
const WEIGHT: swash::Tag = swash::tag_from_bytes(b"wght");

pub(in crate::ui) type Blob = Arc<dyn AsRef<[u8]> + Send + Sync>;

struct Loaded {
    data: Blob,
    index: u32,
    offset: u32,
    key: swash::CacheKey,
    shaper: harfrust::Font,
    /// Where it stands on each of its axes, for a variable font set to a
    /// weight: none for any other.
    coords: Vec<swash::NormalizedCoord>,
    upem: f32,
    ascent: f32,
    descent: f32,
    /// Its capitals' height, in font units (0 if it doesn't say).
    cap_height: f32,
    underline_offset: f32,
    stroke: f32,
    strikeout_offset: f32,
    family: String,
    /// It has colour glyphs (emoji).
    colour: bool,
}

impl Loaded {
    fn new(data: Blob, index: u32, family: String) -> Option<Loaded> {
        let font = swash::FontRef::from_index((*data).as_ref(), index as usize)?;
        let (offset, key) = (font.offset, font.key);
        let metrics = font.metrics(&[]);
        let colour = font.color_palettes().count() > 0
            || font.table(swash::tag_from_bytes(b"CBDT")).is_some()
            || font.table(swash::tag_from_bytes(b"sbix")).is_some();
        let shaper = harfrust::Font::new(data.clone(), index)?;
        Some(Loaded {
            data,
            index,
            offset,
            key,
            shaper,
            coords: Vec::new(),
            upem: metrics.units_per_em.max(1) as f32,
            ascent: metrics.ascent,
            descent: metrics.descent,
            cap_height: metrics.cap_height,
            underline_offset: metrics.underline_offset,
            stroke: metrics.stroke_size,
            strikeout_offset: metrics.strikeout_offset,
            family,
            colour,
        })
    }

    /// The same font set to `weight`, as near as its axis goes: `None` for a
    /// font whose weight is fixed.
    fn at_weight(&self, weight: u16) -> Option<Loaded> {
        let axis = self.font().variations().find_by_tag(WEIGHT)?;
        let weight = f32::from(weight).clamp(axis.min_value(), axis.max_value());
        let mut set = Loaded::new(self.data.clone(), self.index, self.family.clone())?;
        set.coords = self.font().variations().normalized_coords([(WEIGHT, weight)]).collect();
        set.shaper = self.shaper.instance_builder().variations([("wght", weight)]).build();
        Some(set)
    }

    fn font(&self) -> swash::FontRef<'_> {
        swash::FontRef { data: (*self.data).as_ref(), offset: self.offset, key: self.key }
    }

    fn has(&self, c: char) -> bool {
        self.font().charmap().map(c) != 0
    }
}

/// Where lines go in a face, in pixels at a size: from the baseline, down positive.
#[derive(Debug, Clone, Copy)]
pub struct Lines {
    /// The underline's top.
    pub underline: f32,
    /// The strikethrough's top.
    pub strikeout: f32,
    /// How thick they are.
    pub thickness: f32,
}

/// The faces the app draws with, and those found for fallback.
pub struct Fonts {
    bank: font_set::Bank,
    fonts: Vec<Loaded>,
    ui: [FontId; 3],
    uis: [[FontId; 3]; UiFont::ALL.len()],
    /// Regular, bold, italic, bold italic.
    mono: [FontId; 4],
    /// Every terminal font loaded so far, by family: switching back to one
    /// reuses its faces (and the atlas's glyphs for them).
    monos: HashMap<String, [FontId; 4]>,
    db: Option<fontdb::Database>,
    /// The installed faces' coverage, worked out on a thread of its own
    /// once a character first needs a fallback.
    index: Option<Arc<Index>>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    /// New characters still to be looked up this frame.
    lookups: usize,
    deferred: u64,
    loaded: HashMap<fontdb::ID, Option<FontId>>,
    /// Variable fallback fonts set to a weight, each a font of its own (any
    /// other font is itself at every weight).
    weights: HashMap<(FontId, u16), FontId>,
    /// Whose forms shared characters are drawn in: none for the locale's.
    region: FontRegion,
    /// Raised when the fonts characters are drawn in may be others.
    generation: u64,
    /// Installed font files read so far (`None`: unreadable), shared by a
    /// collection's faces.
    files: HashMap<PathBuf, Option<Blob>>,
    /// Font files being read on the reader's thread.
    reading: HashSet<PathBuf>,
    reader: Option<Reader>,
    /// What each character is drawn in, by the face it was asked for in
    /// (bounded: [`FALLBACKS_KEPT`]).
    fallback: HashMap<(char, bool, FontId), Option<FontId>>,
    shaped: HashMap<(FontId, u32, u32, String), Arc<Shaped>>,
    plans: Vec<(FontId, Option<harfrust::Script>, harfrust::ShapePlan)>,
    features: Vec<harfrust::Feature>,
    scaler: swash::scale::ScaleContext,
    /// Each fallback symbol glyph's ink height, per unit of size.
    inks: HashMap<(FontId, u16), f32>,
    /// Characters no installed font has (at most [`UNCOVERED_KEPT`]).
    pub uncovered: BTreeSet<char>,
}

/// Add face `index` of a font file to `fonts`.
fn add(fonts: &mut Vec<Loaded>, data: Blob, index: u32, family: &str) -> Result<FontId, String> {
    let loaded =
        Loaded::new(data, index, family.to_string()).ok_or_else(|| format!("couldn't read the font {family}"))?;
    fonts.push(loaded);
    Ok(FontId(fonts.len() - 1))
}

impl Fonts {
    /// The bundled faces, with `mono` for terminals if it names another
    /// installed family (the setting), and the installed fonts for
    /// fallback.
    pub fn load(mono: &str) -> Result<Fonts, String> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Fonts::with(mono, Some(db))
    }

    /// The bundled faces only, with no fallback (for tests).
    pub fn bundled() -> Fonts {
        Fonts::with(BUNDLED_MONO, None).expect("the bundled fonts load")
    }

    fn with(mono: &str, db: Option<fontdb::Database>) -> Result<Fonts, String> {
        let mut fonts = Vec::new();
        let mut files = HashMap::new();
        let mut uis = [[FontId(0); 3]; UiFont::ALL.len()];
        for (slots, font) in uis.iter_mut().zip(UiFont::ALL) {
            for (slot, data) in slots.iter_mut().zip(bundled::ui(font)) {
                *slot = add(&mut fonts, Arc::new(data), 0, font.name())?;
            }
        }
        let ui = uis[0];
        let mut mono_ids = [FontId(0); 4];
        let chosen = (mono != BUNDLED_MONO).then_some(db.as_ref()).flatten().and_then(|db| query_mono(db, mono, 400));
        match chosen {
            Some(ids) => {
                // Read here, before the first frame: the window has nothing to draw without it.
                let db = db.as_ref().expect("chosen from the database");
                for (slot, id) in mono_ids.iter_mut().zip(ids) {
                    let data = read_now(db, id, &mut files).ok_or_else(|| format!("couldn't read the font {mono}"))?;
                    *slot = add(&mut fonts, data.0, data.1, mono)?;
                }
            }
            None => {
                for (slot, data) in mono_ids.iter_mut().zip(bundled::MONO) {
                    *slot = add(&mut fonts, Arc::new(data), 0, BUNDLED_MONO)?;
                }
            }
        }
        let features = ["-liga", "-calt", "-dlig", "-clig"].iter().filter_map(|f| f.parse().ok()).collect();
        let family = fonts[mono_ids[0].0].family.clone();
        Ok(Fonts {
            bank: Default::default(),
            fonts,
            ui,
            uis,
            mono: mono_ids,
            monos: HashMap::from([(family, mono_ids)]),
            db,
            index: None,
            wake: None,
            lookups: LOOKUPS,
            deferred: 0,
            loaded: HashMap::new(),
            weights: HashMap::new(),
            region: FontRegion::None,
            generation: 0,
            files,
            reading: HashSet::new(),
            reader: None,
            fallback: HashMap::new(),
            shaped: HashMap::new(),
            plans: Vec::new(),
            features,
            scaler: swash::scale::ScaleContext::new(),
            inks: HashMap::new(),
            uncovered: BTreeSet::new(),
        })
    }

    /// The font a UI face is drawn in.
    pub fn face(&self, face: Face) -> FontId {
        self.chosen(face)
    }

    /// The terminal font for a style.
    pub fn mono(&self, bold: bool, italic: bool) -> FontId {
        self.usable(self.terminal()[usize::from(bold) + 2 * usize::from(italic)])
    }

    /// Whether `font` is one of the terminal font's own faces.
    pub fn is_mono(&self, font: FontId) -> bool {
        self.terminal().contains(&font)
    }

    /// The family `font` is in.
    pub fn family_of(&self, font: FontId) -> &str {
        self.lookup(font).map(|f| f.family.as_str()).unwrap_or("")
    }

    /// The family `face` is in.
    pub fn family(&self, face: Face) -> &str {
        self.family_of(self.face(face))
    }

    /// Whether `font` draws in colour (emoji).
    pub fn is_colour(&self, font: FontId) -> bool {
        self.lookup(font).is_some_and(|f| f.colour)
    }

    /// The families loaded for fallback so far.
    pub fn fallbacks(&self) -> Vec<String> {
        let own: BTreeSet<FontId> = self.uis.iter().flatten().chain(self.monos.values().flatten()).copied().collect();
        let mut out: Vec<String> = (0..self.fonts.len())
            .map(FontId)
            .filter(|f| !own.contains(f))
            .map(|f| self.family_of(f).to_string())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    fn lookup(&self, font: FontId) -> Option<&Loaded> {
        self.fonts.get(font.0).or_else(|| self.extra(font).map(|e| &e.loaded))
    }

    fn loaded(&self, font: FontId) -> &Loaded {
        self.lookup(font).expect("a live font")
    }

    /// The ascent and descent of `face` at `size`, both positive.
    pub fn metrics(&self, face: Face, size: f32) -> (f32, f32) {
        let (scale, line) = self.ui_type(face);
        let size = size * scale;
        let (a, d) = self.font_metrics(self.face(face), size);
        let leading = line.map_or(0., |l| (l * size - a - d) / 2.);
        (a + leading, d + leading)
    }

    /// The ascent and descent of `font` at `size`, both positive.
    pub fn font_metrics(&self, font: FontId, size: f32) -> (f32, f32) {
        let f = self.loaded(font);
        (f.ascent * size / f.upem, f.descent.abs() * size / f.upem)
    }

    /// Where the underline and strikethrough go in `font` at `size`.
    pub fn lines(&self, font: FontId, size: f32) -> Lines {
        let f = self.loaded(font);
        let k = size / f.upem;
        let thickness = (f.stroke * k).round().max(1.0);
        let underline = (-f.underline_offset * k).round().max(1.0);
        let strikeout =
            if f.strikeout_offset > 0.0 { -(f.strikeout_offset * k).round() } else { -(size * 0.3).round() };
        Lines { underline, strikeout, thickness }
    }

    /// A new frame: its budget of new characters to look up, and the font
    /// files read since the last.
    pub fn begin_frame(&mut self) {
        self.lookups = LOOKUPS;
        if let Some(reader) = &self.reader {
            while let Ok((path, data)) = reader.results.try_recv() {
                self.reading.remove(&path);
                self.files.insert(path, data.map(|d| Arc::new(d) as Blob));
            }
        }
    }

    /// Characters left out for now (to be looked up again on a later frame),
    /// since the app started.
    pub fn deferred(&self) -> u64 {
        self.deferred
    }

    /// Whether the installed fonts' coverage is still being worked out
    /// (a character not found yet may still be), or a font file found for
    /// one is still being read; the window is woken when either moves on.
    pub fn indexing(&self) -> bool {
        !self.reading.is_empty()
            || self.index.as_ref().is_some_and(|i| !i.done.load(std::sync::atomic::Ordering::SeqCst))
    }

    /// Wake the window when more of the installed fonts' coverage is
    /// known, so rows drawn without a character for now are drawn again.
    pub fn set_wake(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        self.wake = Some(Arc::new(wake));
    }
}

#[cfg(test)]
mod tests;
