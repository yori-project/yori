//! Select a face without adding layout fonts to the device fallback index.
use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Clone, Copy)]
pub(super) struct Style {
    personal: FontId,
    slot: usize,
    weight: u16,
}

impl Style {
    pub(super) fn terminal(slot: usize, personal: FontId) -> Self {
        Self { personal, slot, weight: if slot % 2 == 1 { 700 } else { 400 } }
    }
    pub(super) fn ui(slot: usize, personal: FontId) -> Self {
        Self { personal, slot: 0, weight: [400, 500, 600][slot] }
    }
    pub(super) fn italic(self) -> Self {
        Self { slot: 2, ..self }
    }
    fn weight(self, font: &Font) -> u16 {
        if self.slot % 2 == 1 { 700 } else { font.weight.unwrap_or(self.weight) }
    }
}

struct Candidate {
    bytes: Blob,
    index: u32,
    name: String,
    local: bool,
}

impl Fonts {
    pub(super) fn choose(&mut self, font: &Font, style: Style, batch: &Batch, problems: &mut Vec<Said>) -> FontId {
        let weight = style.weight(font);
        let Some(source) = &font.source else { return self.personal_weight(style, weight) };
        let Some(candidate) = candidate(source, (style.slot & 2) + usize::from(weight >= 600), weight, batch) else {
            return style.personal;
        };
        let mut failed = || {
            let notice = invalid(&candidate.name);
            if !problems.contains(&notice) {
                problems.push(notice)
            }
            style.personal
        };
        if let Some(id) = self.known(&candidate, style.personal, weight) {
            return if self.usable(id) == id { id } else { failed() };
        }
        let shared = self.bank.faces.values().find(|extra| Arc::ptr_eq(&candidate.bytes, &extra.loaded.data));
        let budget = shared.map(|face| face.budget.clone()).unwrap_or_default();
        if budget.load(Ordering::Relaxed) >= STRIKES {
            return failed();
        }
        let Some(loaded) = catch_unwind(AssertUnwindSafe(|| candidate.load(weight))).ok().flatten() else {
            return failed();
        };
        self.bank.next_face += 1;
        let id = FontId(FIRST_LAYOUT + self.bank.next_face);
        self.bank.faces.insert(id, Extra { loaded, local: candidate.local, weight, personal: style.personal, budget });
        id
    }

    pub(super) fn choose_ui(&mut self, font: &Font, style: Style, batch: &Batch, problems: &mut Vec<Said>) -> FontId {
        let id = self.choose(font, style, batch, problems);
        if self.extra(id).is_some_and(|face| face.local)
            && self.dimensions(id, font, font.size.unwrap_or(super::BASE)).is_none()
        {
            let notice = invalid(self.family_of(id));
            if !problems.contains(&notice) {
                problems.push(notice);
            }
            return style.personal;
        }
        id
    }

    fn personal_weight(&self, style: Style, weight: u16) -> FontId {
        if weight == style.weight {
            return style.personal;
        }
        if self.mono.contains(&style.personal) {
            return self.mono[(style.slot & 2) + usize::from(weight >= 600)];
        }
        self.ui[ui_index(weight)]
    }

    fn known(&self, candidate: &Candidate, personal: FontId, weight: u16) -> Option<FontId> {
        self.bank.faces.iter().find_map(|(id, extra)| {
            let same = extra.personal == personal
                && extra.local == candidate.local
                && extra.loaded.index == candidate.index
                && extra.weight == weight
                && std::ptr::eq((*extra.loaded.data).as_ref(), (*candidate.bytes).as_ref());
            same.then_some(*id)
        })
    }
}

fn ui_index(weight: u16) -> usize {
    match weight {
        ..450 => 0,
        450..550 => 1,
        _ => 2,
    }
}

fn candidate(source: &Source, slot: usize, weight: u16, batch: &Batch) -> Option<Candidate> {
    match source {
        Source::File { regular, styles } => {
            let path = slot
                .checked_sub(1)
                .and_then(|i| styles[i].as_ref())
                .or_else(|| (slot == 3).then_some(styles[1].as_ref().or(styles[0].as_ref())).flatten())
                .unwrap_or(regular);
            let bytes = batch.files.get(path).or_else(|| batch.files.get(regular))?.clone();
            Some(Candidate { bytes, index: 0, name: path.clone(), local: !batch.shipped })
        }
        Source::Family(name) => {
            let style = (slot & 2) + usize::from(weight >= 600);
            if let Some(bytes) = shipped(name, style, weight) {
                return Some(Candidate { bytes: Arc::new(bytes), index: 0, name: name.clone(), local: false });
            }
            let (bytes, index) = batch.families.get(&(name.clone(), weight))?.get(slot)?;
            Some(Candidate { bytes: bytes.clone(), index: *index, name: name.clone(), local: false })
        }
    }
}

fn shipped(name: &str, slot: usize, weight: u16) -> Option<&'static [u8]> {
    use crate::model::look::fonts::Shipped;
    match Shipped::named(name)? {
        Shipped::Mono => Some(bundled::MONO[slot]),
        Shipped::Scene => crate::model::layouts::scene::asset(crate::model::layouts::scene::FONTS[slot]),
        Shipped::Interface(family) => Some(bundled::ui(family)[ui_index(weight)]),
    }
}

impl Candidate {
    fn load(&self, weight: u16) -> Option<Loaded> {
        let base = Loaded::new(self.bytes.clone(), self.index, self.name.clone())?;
        if self.local {
            complete_tables(base.font())?;
            let map = base.font().charmap();
            if !('a'..='z').chain('0'..='9').all(|c| map.map(c) != 0) {
                return None;
            }
        }
        Some(base.at_weight(weight).unwrap_or(base))
    }
}

/// Shapers read tables lazily. Check the whole SFNT directory now, including
/// optional tables that the first run of text might never touch.
fn complete_tables(font: swash::FontRef<'_>) -> Option<()> {
    const HEADER: usize = 12;
    const RECORD: usize = 16;
    let directory = font.data.get(font.offset as usize..)?;
    let count = u16::from_be_bytes(directory.get(4..6)?.try_into().ok()?) as usize;
    let records = directory.get(HEADER..HEADER + count * RECORD)?;
    for record in records.as_chunks::<RECORD>().0 {
        let offset = u32::from_be_bytes(record[8..12].try_into().ok()?) as usize;
        let length = u32::from_be_bytes(record[12..].try_into().ok()?) as usize;
        font.data.get(offset..offset.checked_add(length)?)?;
    }
    Some(())
}
