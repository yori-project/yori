//! The font a character is drawn in when its face lacks it: an installed
//! face that has it, in fallback order, looked up a bounded number of
//! characters a frame and remembered in a bounded cache. Its own module as
//! the bounded work fallback does on the window's thread.

use super::index::{Index, Lookup};
use super::reader::Reader;
use super::{FontId, Fonts, Loaded};
use std::path::PathBuf;

impl Fonts {
    /// The font to draw `c` in, given the face it is asked for in,
    /// `primary` (a terminal style's own face, or a UI face): `primary`
    /// when it has it, else an installed font that does (colour emoji
    /// fonts first when `emoji`), else `primary` (its missing-glyph box). The work on the window's thread is bounded: the installed
    /// faces' coverage is worked out on a thread of its own ([`Index`]),
    /// and at most [`LOOKUPS`] new characters are looked up a frame
    /// ([`Fonts::begin_frame`]). A character not answered yet is drawn with
    /// the box for now, counted in [`Fonts::deferred`], and asked again on
    /// a later frame.
    pub fn font_for(&mut self, primary: FontId, c: char, emoji: bool) -> FontId {
        if !emoji && self.loaded(primary).has(c) {
            return primary;
        }
        if let Some(found) = self.fallback.get(&(c, emoji, primary)) {
            return found.unwrap_or(primary);
        }
        // A terminal style's bold or italic: the fallback family's own bold
        // or italic face where it has `c`. A UI face takes its regular face.
        let style = self.mono.iter().position(|m| *m == primary).unwrap_or(0) as u8;
        if self.db.is_none() {
            // No installed fonts (the tests' bundled-only fonts): the box.
            self.remember(c, emoji, primary, None);
            return primary;
        }
        if self.lookups == 0 {
            self.deferred += 1;
            return primary;
        }
        self.lookups -= 1;
        let index = match &self.index {
            Some(index) => index.clone(),
            None => {
                let db = self.db.clone().expect("checked above");
                let index = Index::start(db, self.rank(), self.wake.clone());
                self.index = Some(index.clone());
                index
            }
        };
        let found = match index.find(c, emoji) {
            Lookup::Found(id) => match self.styled(id, c, style) {
                Load::Ready(None) => self.load_installed(id),
                styled => styled,
            },
            Lookup::Missing => Load::Ready(None),
            Lookup::NotYet => Load::Reading,
        };
        let Load::Ready(found) = found else {
            self.deferred += 1;
            return primary;
        };
        let found = match found {
            None if emoji && self.loaded(primary).has(c) => Some(primary),
            other => other,
        };
        self.remember(c, emoji, primary, found);
        found.unwrap_or(primary)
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

    /// The same family's bold or italic face for `style`, when it has `c`.
    fn styled(&mut self, id: fontdb::ID, c: char, style: u8) -> Load {
        if style == 0 {
            return Load::Ready(None);
        }
        let Some(db) = self.db.as_ref() else { return Load::Ready(None) };
        let Some(face) = db.face(id) else { return Load::Ready(None) };
        let Some((family, _)) = face.families.first() else { return Load::Ready(None) };
        let family = family.clone();
        let names = [fontdb::Family::Name(&family)];
        let q = fontdb::Query {
            families: &names,
            weight: if style & 1 == 1 { fontdb::Weight::BOLD } else { face.weight },
            style: if style & 2 == 2 { fontdb::Style::Italic } else { face.style },
            ..Default::default()
        };
        let Some(styled) = db.query(&q).filter(|s| *s != id) else { return Load::Ready(None) };
        match self.load_installed(styled) {
            Load::Ready(Some(font)) => Load::Ready(self.loaded(font).has(c).then_some(font)),
            other => other,
        }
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
            FontId(self.fonts.len() as u16 - 1)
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
    /// faces (for emoji), then CJK and symbol faces, monospace faces, the
    /// common sans faces, and every other.
    fn rank(&self) -> (Vec<fontdb::ID>, Vec<fontdb::ID>) {
        let Some(db) = self.db.as_ref() else { return (Vec::new(), Vec::new()) };
        // CJK faces come in regional variants: the locale's first.
        let region = cjk_region(&std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).unwrap_or_default());
        let mut emoji = Vec::new();
        let mut ranked: Vec<(u8, String, fontdb::ID)> = Vec::new();
        for face in db.faces() {
            let family = face.families.first().map(|f| f.0.clone()).unwrap_or_default();
            let lower = family.to_lowercase();
            if lower.contains("emoji") {
                if face.style == fontdb::Style::Normal {
                    emoji.push(face.id);
                }
                continue;
            }
            // Regular upright faces first within each group: fallback for
            // bold or italic text looks up the styled face afterwards.
            let plain = face.style == fontdb::Style::Normal && face.weight == fontdb::Weight::NORMAL;
            let cjk = lower.contains("cjk");
            let group = if cjk && family.ends_with(region) && lower.contains("mono") {
                0
            } else if cjk && family.ends_with(region) {
                1
            } else if cjk {
                2
            } else if lower.contains("symbol") || lower.contains("math") {
                3
            } else if face.monospaced {
                4
            } else if lower.starts_with("dejavu sans") || lower.starts_with("noto sans") {
                5
            } else {
                6
            };
            ranked.push((group * 2 + u8::from(!plain), family, face.id));
        }
        ranked.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        // Colour faces before monochrome ones that merely have the characters.
        emoji.sort_by_key(|id| !db.face(*id).is_some_and(|f| f.families.iter().any(|(n, _)| n.contains("Color"))));
        (emoji, ranked.into_iter().map(|(_, _, id)| id).collect())
    }
}

/// New characters looked up a frame, at most: the rest draw the
/// missing-glyph box for now and are looked up on later frames.
pub const LOOKUPS: usize = 64;

/// Characters whose font is remembered, at most (then forgotten at once).
const FALLBACKS_KEPT: usize = 16 * 1024;

/// Characters no font has, kept for `state`, at most.
const UNCOVERED_KEPT: usize = 1024;

/// The regional variant of CJK faces (as their families end) for a
/// locale such as `ko_KR.UTF-8`: Japanese's unless it says otherwise.
fn cjk_region(locale: &str) -> &'static str {
    let lower = locale.to_lowercase();
    if lower.starts_with("ko") {
        "KR"
    } else if lower.starts_with("zh_tw") {
        "TC"
    } else if lower.starts_with("zh_hk") || lower.starts_with("zh_mo") {
        "HK"
    } else if lower.starts_with("zh") {
        "SC"
    } else {
        "JP"
    }
}

/// What loading an installed face gave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Load {
    /// Loaded (or not usable: `None`).
    Ready(Option<FontId>),
    /// Its file is still being read.
    Reading,
}
