//! A window owns its set numbers. Glyphs carry face numbers so deferred
//! drawing never depends on which window happens to be active.
use super::*;
use crate::language::{Said, Theirs, messages::layouts as says};
use crate::model::look::fonts::{Faces, Font, Source};
use crate::ui::look_assets::font_file::Batch;
use std::sync::atomic::{AtomicU64, Ordering};
mod source;
#[cfg(test)]
mod tests;

const FIRST_LAYOUT: usize = 1 << 30;
const BASE: f32 = 13.;

#[derive(Default)]
pub(super) struct Bank {
    next: u64,
    next_face: usize,
    pub(super) faces: HashMap<FontId, Extra>,
    sets: HashMap<u64, Selection>,
    pub(super) failed: HashSet<FontId>,
    active: Active,
}

pub(super) struct Extra {
    pub(super) loaded: Loaded,
    pub(super) local: bool,
    pub(super) personal: FontId,
    pub(super) slow: u8,
    weight: u16,
}

pub(in crate::ui) use crate::model::look::fonts::Set;

struct Selection {
    mono: [FontId; 4],
    ui: [FontId; 3],
    faces: Faces,
}

#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct Active(Arc<AtomicU64>);

pub(in crate::ui) struct Guard {
    active: Active,
    previous: u64,
}

impl Active {
    pub fn id(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
    pub fn enter(&self, id: u64) -> Guard {
        Guard { active: self.clone(), previous: self.0.swap(id, Ordering::Relaxed) }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.active.0.store(self.previous, Ordering::Relaxed)
    }
}

impl Fonts {
    pub(in crate::ui) fn install(
        &mut self,
        faces: &Faces,
        batch: &Batch,
        setting: f32,
        problems: &mut Vec<Said>,
    ) -> Set {
        if faces == &Faces::default() {
            return self.personal(setting);
        }
        let mut mono = self.mono;
        let mut ui = self.ui;
        for (style, id) in mono.iter_mut().enumerate() {
            *id = self.choose(&faces.terminal, source::Style::terminal(style, *id), batch, problems);
        }
        for (style, id) in ui.iter_mut().enumerate() {
            let font = if style == 2 { &faces.heading } else { &faces.ui };
            *id = self.choose(font, source::Style::ui(style, *id), batch, problems);
        }
        self.bank.next += 1;
        let id = self.bank.next;
        self.bank.sets.insert(id, Selection { mono, ui, faces: faces.clone() });
        self.measure_set(id, setting)
    }

    pub(in crate::ui) fn measure_set(&mut self, id: u64, setting: f32) -> Set {
        let _guard = self.enter(id);
        let font = &self.bank.sets[&id].faces.terminal;
        let size = font.size.map_or(setting, |size| size * setting / BASE);
        let height = font.line_height.unwrap_or(crate::ui::scene::size::LINE_HEIGHT);
        let width = font.cell_width.unwrap_or(1.);
        let w = (self.measure(Face::Mono, size, "0") * width).round().max(1.);
        Set { id, size, cell: (w, (size * height).round().max(1.)) }
    }

    pub(in crate::ui) fn active(&self) -> Active {
        self.bank.active.clone()
    }
    pub(in crate::ui) fn set_id(&self) -> u64 {
        self.bank.active.id()
    }
    pub(in crate::ui) fn enter(&self, id: u64) -> Guard {
        self.bank.active.enter(id)
    }

    fn selection(&self, face: Face) -> (Option<&Selection>, Face) {
        let (set, role) = match face {
            Face::Bound(set, role) => (set, role.face()),
            role => (self.set_id(), role),
        };
        ((set != 0).then(|| self.bank.sets.get(&set)).flatten(), role)
    }

    pub(super) fn chosen(&self, face: Face) -> FontId {
        let (set, role) = self.selection(face);
        let ui = set.map_or(self.ui, |s| s.ui);
        let id = match role {
            Face::Ui => ui[0],
            Face::UiMedium => ui[1],
            Face::UiSemibold => ui[2],
            Face::Mono => set.map_or(self.mono[0], |s| s.mono[0]),
            Face::Bound(..) => unreachable!("selection returns a role"),
        };
        self.usable(id)
    }

    pub(super) fn ui_type(&self, face: Face) -> (f32, Option<f32>) {
        let (set, role) = self.selection(face);
        let Some(set) = set else { return (1., None) };
        let font = match role {
            Face::UiSemibold => &set.faces.heading,
            Face::Ui | Face::UiMedium => &set.faces.ui,
            _ => return (1., None),
        };
        (font.size.unwrap_or(BASE) / BASE, font.line_height)
    }

    pub(super) fn terminal(&self) -> [FontId; 4] {
        if self.set_id() == 0 {
            return self.mono;
        }
        self.bank.sets.get(&self.set_id()).map_or(self.mono, |s| s.mono)
    }

    pub(super) fn usable(&self, id: FontId) -> FontId {
        if id.0 >= FIRST_LAYOUT && self.bank.failed.contains(&id) { self.bank.faces[&id].personal } else { id }
    }

    pub(super) fn extra(&self, id: FontId) -> Option<&Extra> {
        if id.0 < FIRST_LAYOUT {
            return None;
        }
        self.bank.faces.get(&id)
    }

    pub(in crate::ui) fn has_failures(&self) -> bool {
        !self.bank.failed.is_empty()
    }
    pub(in crate::ui) fn failed_faces(&self, set: u64) -> Vec<Said> {
        let Some(selection) = self.bank.sets.get(&set) else { return Vec::new() };
        selection
            .mono
            .iter()
            .chain(&selection.ui)
            .filter(|id| self.bank.failed.contains(id))
            .map(|id| invalid(self.family_of(*id)))
            .collect()
    }

    pub(in crate::ui) fn retain_sets(&mut self, keep: &HashSet<u64>) -> HashSet<FontId> {
        let before = self.bank.sets.len();
        self.bank.sets.retain(|id, _| keep.contains(id));
        if self.bank.sets.len() == before {
            return HashSet::new();
        }
        let live: HashSet<_> = self.bank.sets.values().flat_map(|s| s.ui.into_iter().chain(s.mono)).collect();
        let gone: HashSet<_> = self.bank.faces.keys().filter(|id| !live.contains(id)).copied().collect();
        self.bank.faces.retain(|id, _| live.contains(id));
        self.bank.failed.retain(|id| live.contains(id));
        self.plans.retain(|(id, ..)| !gone.contains(id));
        self.shaped.retain(|(id, ..), _| !gone.contains(id));
        self.inks.retain(|(id, _), _| !gone.contains(id));
        if !gone.is_empty() {
            self.scaler = swash::scale::ScaleContext::new()
        }
        gone
    }
}

fn invalid(name: &str) -> Said {
    says::font_invalid(Theirs::code(crate::model::layouts::shown_word(name))).into()
}

/// The role of a deferred scene label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Ui,
    Medium,
    Heading,
    Mono,
}
impl Role {
    fn face(self) -> Face {
        match self {
            Self::Ui => Face::Ui,
            Self::Medium => Face::UiMedium,
            Self::Heading => Face::UiSemibold,
            Self::Mono => Face::Mono,
        }
    }
}
impl Face {
    pub(in crate::ui) fn bound(self, id: u64) -> Face {
        let role = match self {
            Self::Ui => Role::Ui,
            Self::UiMedium => Role::Medium,
            Self::UiSemibold => Role::Heading,
            Self::Mono => Role::Mono,
            Self::Bound(..) => return self,
        };
        Face::Bound(id, role)
    }
}

impl Fonts {
    pub(super) fn guarded<T>(&mut self, id: FontId, run: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.bank.failed.contains(&id) {
            return None;
        }
        let start = std::time::Instant::now();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(self))).ok().flatten();
        if start.elapsed() > std::time::Duration::from_millis(50)
            && let Some(face) = self.bank.faces.get_mut(&id)
        {
            face.slow += 1;
            if face.slow >= 3 {
                self.reject(id);
                return None;
            }
        }
        if result.is_none() {
            self.reject(id)
        }
        result
    }

    pub(super) fn reject(&mut self, id: FontId) {
        if self.bank.failed.insert(id) {
            // Different styles may share a file, including its broken shaping rules.
            if let Some(face) = self.bank.faces.get(&id) {
                for (other, style) in &self.bank.faces {
                    if Arc::ptr_eq(&face.loaded.data, &style.loaded.data) {
                        self.bank.failed.insert(*other);
                    }
                }
            }
            self.generation += 1;
            self.shaped.clear();
            self.plans.retain(|(font, ..)| !self.bank.failed.contains(font));
            self.scaler = swash::scale::ScaleContext::new();
            if let Some(wake) = &self.wake {
                wake()
            }
        }
    }
}

impl Fonts {
    pub(in crate::ui) fn personal(&self, size: f32) -> Set {
        let line = crate::ui::scene::size::LINE_HEIGHT;
        let face = self.loaded(self.mono[0]);
        let zero = face.font().charmap().map('0');
        let width = face.font().glyph_metrics(&face.coords).advance_width(zero) * size / face.upem;
        Set { id: 0, size, cell: (width.round().max(1.), (size * line).round().max(1.)) }
    }
}
