//! A window owns its set numbers. Glyphs carry face numbers so deferred
//! drawing never depends on which window happens to be active.
use super::*;
use crate::language::{Said, Theirs, messages::layouts as says};
use crate::model::look::fonts::{Faces, Font, Source};
use crate::model::settings::FONT_BASE as BASE;
use crate::ui::look_assets::font_file::Batch;
use std::sync::atomic::{AtomicU64, Ordering};
mod source;
#[cfg(test)]
mod tests;

const FIRST_LAYOUT: usize = 1 << 30;
const STRIKES: u8 = 3;

#[derive(Default)]
pub(super) struct Bank {
    #[cfg(test)]
    pub(super) shape_delay: std::time::Duration,
    pub(super) coverage: HashMap<(FontId, char), bool>,
    pub(super) bounds: HashMap<(FontId, u16), Option<(f32, f32)>>,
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
    budget: Arc<std::sync::atomic::AtomicU8>,
    weight: u16,
}

pub(in crate::ui) use crate::model::look::fonts::Set;

struct Selection {
    mono: [FontId; 4],
    ui: [FontId; 3],
    italic: [FontId; 3],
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
        let mut italic = self.ui;
        for (style, id) in mono.iter_mut().enumerate() {
            *id = self.choose(&faces.terminal, source::Style::terminal(style, *id), batch, problems);
        }
        for (style, id) in ui.iter_mut().enumerate() {
            let font = if style == 2 { &faces.heading } else { &faces.ui };
            let regular = source::Style::ui(style, *id);
            *id = self.choose_ui(font, regular, batch, problems);
            italic[style] = if matches!(&font.source,Some(Source::File{styles,..}) if styles[1].is_some()||styles[2].is_some())
            {
                self.choose_ui(font, regular.italic(), batch, problems)
            } else {
                *id
            };
        }
        self.bank.next += 1;
        let id = self.bank.next;
        self.bank.sets.insert(id, Selection { mono, ui, italic, faces: faces.clone() });
        self.validate_set(id, setting, problems)
    }

    fn validate_set(&mut self, id: u64, setting: f32, problems: &mut Vec<Said>) -> Set {
        let selection = &self.bank.sets[&id];
        let font = selection.faces.terminal.clone();
        let size = font.size.map_or(setting, |size| size * setting / BASE);
        let mut measured = None;
        for (slot, face) in selection.mono.into_iter().enumerate() {
            if slot != 0 && !self.extra(face).is_some_and(|f| f.local) {
                continue;
            }
            if let Some(cell) = self.dimensions(face, &font, size) {
                if slot == 0 {
                    measured = Some(Set { id, size, cell });
                }
                continue;
            }
            let problem = invalid(self.family_of(face));
            if !problems.contains(&problem) {
                problems.push(problem)
            }
            self.bank.sets.get_mut(&id).unwrap().mono[slot] = self.mono[slot];
        }
        if let Some(set) = measured.filter(|_| self.usable(self.bank.sets[&id].mono[0]) == self.bank.sets[&id].mono[0])
        {
            return set;
        }
        self.personal_terminal(id, setting)
    }

    fn dimensions(&mut self, face: FontId, font: &Font, size: f32) -> Option<(f32, f32)> {
        let line = font.line_height.unwrap_or(crate::ui::scene::size::LINE_HEIGHT);
        let glyphs = self.shape_run(face, size, "0");
        if glyphs.iter().any(|g| g.id == 0) {
            return None;
        }
        let advance: f32 = glyphs.iter().map(|g| g.advance).sum();
        let (a, d) = self.font_metrics(face, size);
        let w = (advance * font.cell_width.unwrap_or(1.)).round();
        let h = (size * line).round();
        [w, h, (a + d).round()].into_iter().all(|n| (2.0..=200.).contains(&n)).then_some((w, h))
    }

    fn personal_terminal(&mut self, id: u64, setting: f32) -> Set {
        let set = self.bank.sets.get_mut(&id).unwrap();
        set.mono = self.mono;
        set.faces.terminal = Font::default();
        Set { id, ..self.personal(setting) }
    }

    pub(in crate::ui) fn measure_set(&mut self, id: u64, setting: f32) -> Set {
        if self.bank.failed.contains(&self.bank.sets[&id].mono[0]) {
            return self.personal_terminal(id, setting);
        }
        self.validate_set(id, setting, &mut Vec::new())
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
        let ui = set.map_or(self.ui, |s| {
            if matches!(face, Face::Bound(_, Role::Italic | Role::HeadingItalic)) { s.italic } else { s.ui }
        });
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
            .chain(&selection.italic)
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
        let live: HashSet<_> =
            self.bank.sets.values().flat_map(|s| s.ui.into_iter().chain(s.italic).chain(s.mono)).collect();
        let gone: HashSet<_> = self.bank.faces.keys().filter(|id| !live.contains(id)).copied().collect();
        self.bank.faces.retain(|id, _| live.contains(id));
        self.bank.failed.retain(|id| live.contains(id));
        self.plans.retain(|(id, ..)| !gone.contains(id));
        self.shaped.retain(|(id, ..), _| !gone.contains(id));
        self.bank.coverage.retain(|(id, _), _| !gone.contains(id));
        self.bank.bounds.retain(|(id, _), _| !gone.contains(id));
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
    Italic,
    HeadingItalic,
    Ui,
    Medium,
    Heading,
    Mono,
}
impl Role {
    fn face(self) -> Face {
        match self {
            Self::Ui | Self::Italic => Face::Ui,
            Self::Medium => Face::UiMedium,
            Self::Heading | Self::HeadingItalic => Face::UiSemibold,
            Self::Mono => Face::Mono,
        }
    }
}
impl Face {
    pub(in crate::ui) fn italic(self, set: u64) -> Self {
        match self {
            Self::Ui => Self::Bound(set, Role::Italic),
            Self::UiSemibold => Self::Bound(set, Role::HeadingItalic),
            _ => self,
        }
    }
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

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(self))).ok().flatten();
        if result.is_none() {
            self.reject(id)
        }
        result
    }

    pub(super) fn slow_shape(&mut self, id: FontId) -> bool {
        let strikes = self.bank.faces[&id].budget.fetch_add(1, Ordering::Relaxed);
        if strikes + 1 < STRIKES {
            return false;
        }
        self.reject(id);
        true
    }

    pub(super) fn reject(&mut self, id: FontId) {
        if self.bank.failed.insert(id) {
            // Different styles may share a file, including its broken shaping rules.
            if let Some(face) = self.bank.faces.get(&id) {
                face.budget.store(STRIKES, Ordering::Relaxed);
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
