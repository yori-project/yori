//! The terminal font: an installed family's four faces found and read on
//! a thread of their own, then drawn in from the next frame, or the bundled
//! font when they aren't found. Its own module as the one face the
//! settings change while the app runs.

use super::{BUNDLED_MONO, Blob, FontId, Fonts, Loaded, bundled};
use crate::model::ui_font::UiFont;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A terminal font's four faces (regular, bold, italic, bold italic) read
/// from the installed fonts, for [`Fonts::set_mono`]: found and read on a
/// thread of its own ([`Fonts::find_mono`]), never the window's.
pub struct MonoFaces {
    family: String,
    /// `None`: no installed family has that name (the bundled font draws).
    faces: Option<Vec<(Blob, u32)>>,
}

impl MonoFaces {
    /// The family looked for.
    pub fn family(&self) -> &str {
        &self.family
    }
}

impl Fonts {
    /// Find `family` among the installed fonts and read its faces (the
    /// setting `terminal_font`, changed while the app runs). Slow, reading
    /// the font list and files: call it on a thread of its own.
    pub fn find_mono(family: &str) -> MonoFaces {
        let family = family.trim().to_string();
        if family.eq_ignore_ascii_case(BUNDLED_MONO) {
            return MonoFaces { family: BUNDLED_MONO.into(), faces: None };
        }
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let mut files = HashMap::new();
        let faces = query_mono(&db, &family)
            .and_then(|ids| ids.into_iter().map(|id| read_now(&db, id, &mut files)).collect::<Option<Vec<_>>>());
        MonoFaces { family, faces }
    }

    /// Draw the interface in `font` from now on (each is loaded).
    pub fn set_ui(&mut self, font: UiFont) {
        let i = UiFont::ALL.iter().position(|f| *f == font).unwrap_or(0);
        self.ui = self.uis[i];
    }

    /// Draw terminals in `faces` from now on: the bundled font when
    /// they weren't found (or don't load). Whether they were.
    pub fn set_mono(&mut self, faces: MonoFaces) -> bool {
        let MonoFaces { family, faces } = faces;
        let ids = match self.monos.get(&family) {
            Some(ids) => Some(*ids),
            None => faces.and_then(|faces| {
                let start = self.fonts.len();
                let mut ids = [FontId(0); 4];
                for (slot, (data, index)) in ids.iter_mut().zip(faces) {
                    let loaded = Loaded::new(data, index, family.clone())?;
                    self.fonts.push(loaded);
                    *slot = FontId(self.fonts.len() as u16 - 1);
                }
                debug_assert_eq!(self.fonts.len(), start + 4);
                self.monos.insert(family.clone(), ids);
                Some(ids)
            }),
        };
        let found = ids.is_some() || family == BUNDLED_MONO;
        let ids = match ids {
            Some(ids) => ids,
            None => match self.monos.get(BUNDLED_MONO) {
                Some(ids) => *ids,
                None => {
                    let mut ids = [FontId(0); 4];
                    for (slot, data) in ids.iter_mut().zip(bundled::MONO) {
                        let loaded =
                            Loaded::new(Arc::new(data), 0, BUNDLED_MONO.into()).expect("the bundled fonts load");
                        self.fonts.push(loaded);
                        *slot = FontId(self.fonts.len() as u16 - 1);
                    }
                    self.monos.insert(BUNDLED_MONO.into(), ids);
                    ids
                }
            },
        };
        if ids != self.mono {
            self.mono = ids;
            // What each character falls back to depends on the face it lacked.
            self.fallback.clear();
        }
        found
    }
}

/// The installed faces of `mono` (regular, bold, italic, bold italic; a
/// style the family lacks is its regular face), if it's installed.
pub(super) fn query_mono(db: &fontdb::Database, mono: &str) -> Option<Vec<fontdb::ID>> {
    let styles = [
        (fontdb::Weight::NORMAL, fontdb::Style::Normal),
        (fontdb::Weight::BOLD, fontdb::Style::Normal),
        (fontdb::Weight::NORMAL, fontdb::Style::Italic),
        (fontdb::Weight::BOLD, fontdb::Style::Italic),
    ];
    let family = [fontdb::Family::Name(mono)];
    let found: Vec<Option<fontdb::ID>> = styles
        .iter()
        .map(|(weight, style)| {
            let id =
                db.query(&fontdb::Query { families: &family, weight: *weight, style: *style, ..Default::default() })?;
            db.face(id).is_some_and(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(mono))).then_some(id)
        })
        .collect();
    found[0].map(|regular| found.iter().map(|f| f.unwrap_or(regular)).collect::<Vec<_>>())
}

/// The bytes of installed face `id` and its index in them, read here and
/// now (the terminal font chosen at start, before the first frame), once
/// a file.
pub(super) fn read_now(
    db: &fontdb::Database,
    id: fontdb::ID,
    files: &mut HashMap<PathBuf, Option<Blob>>,
) -> Option<(Blob, u32)> {
    let (source, index) = db.face_source(id)?;
    let data = match source {
        fontdb::Source::File(path) => {
            files.entry(path).or_insert_with_key(|path| std::fs::read(path).ok().map(|d| Arc::new(d) as Blob)).clone()
        }
        fontdb::Source::Binary(data) | fontdb::Source::SharedFile(_, data) => Some(data),
    };
    Some((data?, index))
}
