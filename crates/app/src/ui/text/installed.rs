//! The fonts installed on this system, and whether one can write a region's
//! language. Its own module as what is looked at before a language is shown.

use super::region::Region;
use super::{Fonts, bundled};
use crate::language::FontRegion;
use crate::model::ui_font::UiFont;
use crate::model::viewer::SvgFonts;
use fontdb::{Family, Query, Source};
use std::sync::Arc;

/// The fonts installed now, for [`Fonts::use_installed`]: read off the
/// window's thread.
pub struct Installed {
    pub(super) db: fontdb::Database,
}

impl Installed {
    /// Read the system's fonts. Slow: it opens each.
    pub fn read() -> Installed {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Installed { db }
    }

    /// The same fonts `fonts` falls back to now.
    pub fn of(fonts: &Fonts) -> Installed {
        Installed { db: fonts.db.clone().unwrap_or_default() }
    }

    /// These fonts and the bundled ones, for a previewed SVG's text: a generic
    /// family nothing installed answers is one of the bundled.
    pub fn for_svg(self) -> SvgFonts {
        let mut db = self.db;
        let sans = add_bundled(&mut db, &bundled::ui(UiFont::ALL[0]));
        let mono = add_bundled(&mut db, &bundled::MONO);
        let missing = |family: Family| db.query(&Query { families: &[family], ..Query::default() }).is_none();
        let (no_serif, no_sans, no_mono) =
            (missing(Family::Serif), missing(Family::SansSerif), missing(Family::Monospace));
        if no_serif {
            db.set_serif_family(&sans);
        }
        if no_sans {
            db.set_sans_serif_family(&sans);
        }
        if no_mono {
            db.set_monospace_family(&mono);
        }
        SvgFonts(Arc::new(db))
    }

    /// With the font whose file holds `bytes`.
    pub fn and(mut self, bytes: Vec<u8>) -> Installed {
        self.db.load_font_data(bytes);
        self
    }

    /// Without those made for `region`.
    pub fn without(mut self, region: FontRegion) -> Installed {
        for id in made_for(&self.db, region).collect::<Vec<_>>() {
            self.db.remove_face(id);
        }
        self
    }

    /// Whether one is made for `region` and can write its language.
    pub fn writes(&self, region: FontRegion) -> bool {
        made_for(&self.db, region).any(|id| writes(&self.db, id, region))
    }
}

/// Add bundled `files` of one family to `db`: its name.
fn add_bundled(db: &mut fontdb::Database, files: &[&'static [u8]]) -> String {
    let mut family = String::new();
    for file in files {
        for id in db.load_font_source(Source::Binary(Arc::new(*file))) {
            let named = db.face(id).and_then(|face| face.families.first());
            family = named.map_or(family, |(name, _)| name.clone());
        }
    }
    family
}

/// The faces that say they are made for `region`.
fn made_for(db: &fontdb::Database, region: FontRegion) -> impl Iterator<Item = fontdb::ID> {
    let region = Region::of(region, "");
    db.faces().filter(|face| region.place(face).is_some()).map(|face| face.id)
}

/// Whether face `id` has the letters of `region`'s language.
fn writes(db: &fontdb::Database, id: fontdb::ID, region: FontRegion) -> bool {
    let has = |data: &[u8], index| {
        let map = swash::FontRef::from_index(data, index as usize).map(|font| font.charmap());
        map.is_some_and(|map| Region::of(region, "").written_with(|c| map.map(c) != 0))
    };
    db.with_face_data(id, has).unwrap_or(false)
}
