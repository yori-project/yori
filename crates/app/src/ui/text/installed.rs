//! The fonts installed on this system, and whether one can write a region's
//! language. Its own module as what is looked at before a language is shown.

use super::Fonts;
use super::region::Region;
use crate::language::FontRegion;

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
