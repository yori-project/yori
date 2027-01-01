//! The font a character is drawn in when its face lacks it: an installed
//! face that has it, in fallback order, looked up a bounded number of
//! characters a frame and remembered in a bounded cache. Its own module as
//! the bounded work fallback does on the window's thread.

use super::index::{Index, Lookup, Order, Wanted};
use super::installed::Installed;
use super::reader::Reader;
use super::region::Region;
use super::{FontId, Fonts, Loaded};
use crate::language::FontRegion;
use std::path::PathBuf;

impl Fonts {
    /// The font to draw `c` in, given the face it is asked for in,
    /// `primary` (a terminal style's own face, or a UI face): `primary`
    /// when it has it, else an installed font that does (colour emoji
    /// fonts first when `emoji`, then the region's own), at the weight
    /// nearest `primary`'s, else `primary` (its missing-glyph box).
    ///
    /// The work on the window's thread is bounded: the installed
    /// faces' coverage is worked out on a thread of its own ([`Index`]),
    /// and at most [`LOOKUPS`] new characters are looked up a frame
    /// ([`Fonts::begin_frame`]). `None` for a character not answered yet:
    /// nothing is drawn for it, it is counted in [`Fonts::deferred`], and
    /// asked again on a later frame.
    pub fn font_for(&mut self, primary: FontId, c: char, emoji: bool) -> Option<FontId> {
        if let Some(extra) = self.extra(primary) {
            let own = extra.personal;
            if !emoji && self.guarded(primary, |fonts| Some(fonts.loaded(primary).has(c))).unwrap_or(false) {
                return Some(primary);
            }
            return self.personal_fallback(own, c, emoji);
        }
        if !emoji && self.loaded(primary).has(c) {
            return Some(primary);
        }
        self.device_fallback(primary, c, emoji)
    }

    pub(super) fn device_fallback(&mut self, primary: FontId, c: char, emoji: bool) -> Option<FontId> {
        if let Some(found) = self.fallback.get(&(c, emoji, primary)) {
            return Some(found.unwrap_or(primary));
        }
        if self.db.is_none() {
            // No installed fonts (the tests' bundled-only fonts): the box.
            self.remember(c, emoji, primary, None);
            return Some(primary);
        }
        if self.lookups == 0 {
            self.deferred += 1;
            return None;
        }
        self.lookups -= 1;
        let Load::Ready(found) = self.look_up(primary, c, emoji) else {
            self.deferred += 1;
            return None;
        };
        let found = match found {
            None if emoji && self.loaded(primary).has(c) => Some(primary),
            other => other,
        };
        self.remember(c, emoji, primary, found);
        Some(found.unwrap_or(primary))
    }

    pub(super) fn shipped_for(&mut self, own: FontId) -> Option<FontId> {
        if let Some(at) = self.mono.iter().position(|id| *id == own) {
            return Some(self.bundled_mono()[at]);
        }
        Some(self.uis[0][self.ui.iter().position(|id| *id == own)?])
    }

    fn personal_fallback(&mut self, own: FontId, c: char, emoji: bool) -> Option<FontId> {
        if !emoji && !self.loaded(own).has(c) {
            let shipped = self.shipped_for(own)?;
            if self.loaded(shipped).has(c) {
                return Some(shipped);
            }
        }
        self.font_for(own, c, emoji)
    }

    /// The installed font `c` is drawn in for `primary`: the next that has it
    /// where one's file can't be read.
    fn look_up(&mut self, primary: FontId, c: char, emoji: bool) -> Load {
        let index = match &self.index {
            Some(index) => index.clone(),
            None => {
                let db = self.db.clone().expect("the caller checked");
                self.index.insert(Index::start(db, self.order(), self.wake.clone())).clone()
            }
        };
        let wanted = Wanted { c, emoji, terminal: self.mono.contains(&primary) };
        let style = self.style_of(primary);
        loop {
            let id = match index.find(wanted, |id| self.loaded.get(&id) != Some(&None)) {
                Lookup::Found(id) => id,
                Lookup::Missing => return Load::Ready(None),
                Lookup::NotYet => return Load::Reading,
            };
            let font = match self.styled(id, c, style) {
                Load::Ready(None) => self.load_installed(id),
                styled => styled,
            };
            match font {
                Load::Ready(Some(font)) => return Load::Ready(Some(self.at_weight(font, style.weight))),
                Load::Ready(None) => continue,
                Load::Reading => return Load::Reading,
            }
        }
    }

    /// How `primary` is set.
    fn style_of(&self, primary: FontId) -> Style {
        if let Some(at) = self.mono.iter().position(|font| *font == primary) {
            return Style { weight: if at & 1 == 1 { 700 } else { 400 }, italic: at & 2 == 2 };
        }
        let at = self.uis.iter().find_map(|font| font.iter().position(|face| *face == primary));
        Style { weight: [400, 500, 600][at.unwrap_or(0)], italic: false }
    }

    /// Keep what `c` is drawn in, in a bounded cache.
    fn remember(&mut self, c: char, emoji: bool, primary: FontId, found: Option<FontId>) {
        if self.fallback.len() >= FALLBACKS_KEPT {
            self.fallback.clear();
        }
        self.fallback.insert((c, emoji, primary), found);
        if found.is_none() && self.uncovered.len() < UNCOVERED_KEPT {
            self.uncovered.insert(c);
        }
    }

    /// The face of the same family nearest `style`, when it has `c` and
    /// isn't `id` itself.
    fn styled(&mut self, id: fontdb::ID, c: char, style: Style) -> Load {
        if style == Style::REGULAR {
            return Load::Ready(None);
        }
        let Some(db) = self.db.as_ref() else { return Load::Ready(None) };
        let Some(face) = db.face(id) else { return Load::Ready(None) };
        let Some((family, _)) = face.families.first() else { return Load::Ready(None) };
        let family = family.clone();
        let names = [fontdb::Family::Name(&family)];
        let q = fontdb::Query {
            families: &names,
            weight: if style.weight == Style::REGULAR.weight { face.weight } else { fontdb::Weight(style.weight) },
            style: if style.italic { fontdb::Style::Italic } else { face.style },
            ..Default::default()
        };
        let Some(styled) = db.query(&q).filter(|s| *s != id) else { return Load::Ready(None) };
        match self.load_installed(styled) {
            Load::Ready(Some(font)) => Load::Ready(self.loaded(font).has(c).then_some(font)),
            other => other,
        }
    }

    /// `font` at `weight`: a font of its own where it is a variable one, else
    /// `font`.
    fn at_weight(&mut self, font: FontId, weight: u16) -> FontId {
        if let Some(known) = self.weights.get(&(font, weight)) {
            return *known;
        }
        let set = self.loaded(font).at_weight(weight).map(|loaded| {
            self.fonts.push(loaded);
            FontId(self.fonts.len() - 1)
        });
        *self.weights.entry((font, weight)).or_insert(set.unwrap_or(font))
    }

    /// Draw the characters Chinese, Japanese and Korean share in `region`'s
    /// forms from now on.
    pub fn set_region(&mut self, region: FontRegion) {
        if region == self.region {
            return;
        }
        self.region = region;
        self.fallback_changed();
    }

    /// Fall back to `installed`'s faces from now on.
    pub fn use_installed(&mut self, installed: Installed) {
        self.db = Some(installed.db);
        self.loaded.clear();
        self.fallback_changed();
    }

    /// What each character was drawn in, and the text shaped with it, are
    /// forgotten: it may be drawn in others now.
    fn fallback_changed(&mut self) {
        self.index = None;
        self.fallback.clear();
        self.shaped.clear();
        self.uncovered.clear();
        self.generation += 1;
    }

    /// Which choice of fonts text is shaped with: another number, and what
    /// was shaped before may be drawn in the wrong ones.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Installed face `id`, loaded: at once when its file has been read,
    /// else [`Load::Reading`] while the reader's thread reads it (the
    /// window's thread never reads a font file while drawing).
    pub(super) fn load_installed(&mut self, id: fontdb::ID) -> Load {
        if let Some(known) = self.loaded.get(&id) {
            return Load::Ready(*known);
        }
        let Some(db) = self.db.as_ref() else { return Load::Ready(None) };
        let Some((source, index)) = db.face_source(id) else { return Load::Ready(None) };
        let family = db.face(id).and_then(|f| f.families.first().map(|f| f.0.clone())).unwrap_or_default();
        let data = match source {
            fontdb::Source::File(path) => match self.files.get(&path) {
                Some(data) => data.clone(),
                None => {
                    self.read(path);
                    return Load::Reading;
                }
            },
            fontdb::Source::Binary(data) | fontdb::Source::SharedFile(_, data) => Some(data),
        };
        let font = data.and_then(|data| Loaded::new(data, index, family)).map(|l| {
            self.fonts.push(l);
            FontId(self.fonts.len() - 1)
        });
        self.loaded.insert(id, font);
        Load::Ready(font)
    }

    /// Ask the reader's thread for `path` (once), starting it the first time.
    fn read(&mut self, path: PathBuf) {
        if self.reading.contains(&path) {
            return;
        }
        if self.reader.is_none() {
            self.reader = Reader::start(self.wake.clone());
        }
        match &mut self.reader {
            Some(reader) if reader.requests.send(path.clone()).is_ok() => {
                #[cfg(test)]
                {
                    reader.asked += 1;
                }
                self.reading.insert(path);
            }
            // No thread: the file is never read, its characters keep the box.
            _ => {
                self.files.insert(path, None);
            }
        }
    }

    /// The installed faces in the order fallback tries them: colour emoji
    /// faces (for emoji), then the region's own, other regions', symbol
    /// faces, monospace faces, the common sans faces, and every other.
    fn order(&self) -> Order {
        let locale = std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).unwrap_or_default();
        let region = Region::of(self.region, &locale);
        let faces: Vec<&fontdb::FaceInfo> = self.db.iter().flat_map(|db| db.faces()).collect();
        let (emoji, text): (Vec<_>, Vec<_>) =
            faces.into_iter().partition(|face| family_of(face).to_lowercase().contains("emoji"));
        // Regular upright faces first within each group: fallback for
        // bold or italic text looks up the styled face afterwards.
        let plain =
            |face: &fontdb::FaceInfo| face.style == fontdb::Style::Normal && face.weight == fontdb::Weight::NORMAL;
        let mut own = Vec::new();
        let mut rest = Vec::new();
        for face in text {
            match region.place(face) {
                Some(place) => own.push(((place, !plain(face), family_of(face)), face)),
                None => rest.push(((group(face), !plain(face), family_of(face)), face)),
            }
        }
        own.sort_by_key(|(place, _)| *place);
        rest.sort_by_key(|(place, _)| *place);
        // Colour faces before monochrome ones that merely have the characters.
        let mut emoji: Vec<_> = emoji.into_iter().filter(|face| face.style == fontdb::Style::Normal).collect();
        emoji.sort_by_key(|face| !face.families.iter().any(|(name, _)| name.contains("Color")));
        Order {
            region,
            emoji: emoji.into_iter().map(|face| face.id).collect(),
            own: own.into_iter().map(|(_, face)| (face.id, is_monospaced(face))).collect(),
            rest: rest.into_iter().map(|(_, face)| face.id).collect(),
        }
    }
}

/// How a face is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Style {
    weight: u16,
    italic: bool,
}

impl Style {
    const REGULAR: Style = Style { weight: 400, italic: false };
}

/// `face`'s family.
fn family_of(face: &fontdb::FaceInfo) -> &str {
    face.families.first().map(|(name, _)| name.as_str()).unwrap_or_default()
}

/// Whether `face`'s Latin letters are all as wide as each other: some CJK
/// families say so only in their name.
fn is_monospaced(face: &fontdb::FaceInfo) -> bool {
    face.monospaced || family_of(face).contains("Mono")
}

/// Where a face not made for the text's region stands, least first.
fn group(face: &fontdb::FaceInfo) -> u8 {
    let family = family_of(face).to_lowercase();
    if family.contains("cjk") {
        0
    } else if family.contains("symbol") || family.contains("math") {
        1
    } else if face.monospaced {
        2
    } else if family.starts_with("dejavu sans") || family.starts_with("noto sans") {
        3
    } else {
        4
    }
}

/// New characters looked up a frame, at most: the rest draw
/// nothing for now and are looked up on later frames.
pub const LOOKUPS: usize = 64;

/// Characters whose font is remembered, at most (then forgotten at once).
const FALLBACKS_KEPT: usize = 16 * 1024;

/// Characters no font has, kept for `state`, at most.
const UNCOVERED_KEPT: usize = 1024;

/// What loading an installed face gave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Load {
    /// Loaded (or not usable: `None`).
    Ready(Option<FontId>),
    /// Its file is still being read.
    Reading,
}
