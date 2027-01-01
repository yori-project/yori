//! A switch has one measurement, after the complete set of faces arrives.
use super::{App, Dressed, Dressing};
use crate::model::layouts::{Folder, Layout};
use crate::model::look::fonts::{Faces, Shipped, Source};
use crate::ui::look_assets::font_file::{Answer, BUDGET, Batch, Request};
use crate::ui::text::Fonts;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

const FIRST_FRAME: Duration = Duration::from_millis(300);

#[derive(Default)]
pub(super) struct FontLoad {
    request: Option<Request>,
    ready: Option<Arc<Batch>>,
    previous: Option<Arc<Batch>>,
    answer: Option<Arc<Answer>>,
    started: Option<Instant>,
    preview: bool,
    timed_out: bool,
    changed: bool,
    checked_generation: Option<u64>,
}

impl FontLoad {
    pub(super) fn begin(&mut self, dressed: &Dressed, layout: &Layout, folder: &Folder, revision: u64) {
        if let Some(old) = self.request.take()
            && let Some(batch) = self.ready.take()
            && old.folder == *folder
        {
            self.previous = Some(batch);
        } else {
            self.previous = None
        }
        self.checked_generation = None;
        self.answer = None;
        self.started = None;
        self.preview = false;
        self.timed_out = false;
        let families = device_families(dressed);
        self.changed = true;
        let paths = layout.font_files.iter().cloned().collect::<Vec<_>>();
        if paths.is_empty() && families.is_empty() {
            self.previous = None;
            self.ready = None;
            return;
        }
        self.request = Some(Request { folder: folder.clone(), revision, paths, families });
    }
}

fn device_families(dressed: &Dressed) -> Vec<(String, u16)> {
    let mut families = BTreeSet::new();
    for node in dressed.nodes.values() {
        let f = &node.fonts;
        for (font, weight) in [(&f.terminal, 400), (&f.ui, 400), (&f.ui, 500), (&f.heading, 600)] {
            if let Some(Source::Family(name)) = &font.source
                && Shipped::named(name).is_none()
            {
                families.insert((name.clone(), font.weight.unwrap_or(weight)));
            }
        }
        if let Some(Source::Family(name)) = &f.terminal.source
            && Shipped::named(name).is_none()
        {
            families.insert((name.clone(), 700));
        }
    }
    families.into_iter().collect()
}

impl Dressing {
    pub(in crate::ui) fn loading_fonts(&self) -> bool {
        !self.fonts.timed_out && self.fonts.request.is_some() && self.fonts.ready.is_none()
    }

    pub(in crate::ui) fn holds_frame(&self) -> bool {
        self.loading_fonts() && !self.fonts.preview
    }

    fn advance_fonts(&mut self, now: Instant, drawn: u64) -> bool {
        if !self.loading_fonts() {
            return false;
        }
        let load = &mut self.fonts;
        let started = *load.started.get_or_insert(now);
        if now >= started + BUDGET {
            // Refusal is final for this revision. Late answers must never
            // cause a second measurement, even across a shared reader.
            load.timed_out = true;
            load.answer = None;
            load.previous = None;
            self.problems.push(crate::language::messages::layouts::font_slow().into());
            return true;
        }
        if let Some(batch) = load.answer.as_ref().and_then(|a| a.get()) {
            load.ready = Some(batch.clone());
            load.previous = None;
            return true;
        }
        if !load.preview && drawn == 0 && now >= started + FIRST_FRAME {
            load.preview = true;
            return true;
        }
        false
    }

    pub(in crate::ui) fn apply_fonts(&mut self, fonts: &mut Fonts, setting: f32) {
        if !self.fonts.changed || self.loading_fonts() {
            return;
        }
        self.unpresented = true;
        self.fonts.changed = false;
        let Some(d) = &mut self.shown else { return };
        let empty = Batch::default();
        let batch = self.fonts.ready.as_deref().unwrap_or(&empty);
        self.problems.extend(batch.problems.iter().cloned());
        if self.fonts.timed_out || d.nodes.values().all(|n| n.fonts == Faces::default()) {
            return;
        }
        let mut installed = Vec::new();
        for (id, n) in &d.nodes {
            let same = installed.iter().find_map(|(faces, set)| (*faces == &n.fonts).then_some(*set));
            let set = same.unwrap_or_else(|| {
                let set = fonts.install(&n.fonts, batch, setting, &mut self.problems);
                installed.push((&n.fonts, set));
                set
            });
            if let Some(entry) = Arc::make_mut(&mut d.sizes).get_mut(id) {
                entry.font = Some(set)
            }
        }
        d.active = Some((fonts.active(), fonts.personal(setting)));
    }

    #[cfg(test)]
    pub(in crate::ui) fn load_fonts(&mut self, fonts: &mut Fonts, setting: f32) {
        if let Some(key) = self.fonts.request.as_ref().filter(|_| self.loading_fonts()) {
            self.fonts.ready = Some(Arc::new(Batch::load(key, None)));
        }
        self.apply_fonts(fonts, setting);
    }

    fn failures_of_fonts(&mut self, fonts: &mut Fonts, setting: f32) -> bool {
        let Some(d) = &mut self.shown else { return false };
        let generation = fonts.generation();
        if self.fonts.checked_generation == Some(generation) || d.active.is_none() {
            return false;
        }
        self.fonts.checked_generation = Some(generation);
        if !fonts.has_failures() {
            return false;
        }
        let mut changed = false;
        for node in Arc::make_mut(&mut d.sizes).values_mut() {
            let Some(set) = &mut node.font else { continue };
            for problem in fonts.failed_faces(set.id) {
                if !self.problems.contains(&problem) {
                    self.problems.push(problem);
                    changed = true
                }
                let next = fonts.measure_set(set.id, setting);
                changed |= *set != next;
                *set = next;
            }
        }
        self.unpresented |= changed;
        changed
    }
}

impl App {
    pub(super) fn fonts_turn(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for ui in self.wins.values_mut() {
            if ui.dressing.loading_fonts() {
                let load = &mut ui.dressing.fonts;
                if load.answer.is_none()
                    && let Some(key) = &load.request
                {
                    load.answer = self.assets.fonts.start(key.clone(), load.previous.clone(), self.proxy.clone(), now);
                }
                #[cfg(feature = "harness")]
                if self.assets.fonts.reader.holds(load.answer.as_ref()) {
                    continue;
                }
                changed |= ui.dressing.advance_fonts(now, ui.drawn);
            }
            changed |= ui.dressing.failures_of_fonts(&mut self.fonts, self.settings.terminal_font_size);
        }
        changed
    }

    #[cfg(feature = "harness")]
    pub(in crate::ui) fn reader_blocked(&self) -> bool {
        self.assets.fonts.reader.holds(self.ui().dressing.fonts.answer.as_ref())
    }

    #[cfg(feature = "harness")]
    pub(in crate::ui) fn expire_fonts(&mut self) -> Result<(), String> {
        if !self.reader_blocked() {
            return Err("no reader held for this window".into());
        }
        let now = Instant::now();
        let ui = self.ui_mut();
        ui.dressing.fonts.started = Some(now);
        ui.dressing.advance_fonts(now + BUDGET, ui.drawn);
        self.measure();
        self.redraw_all();
        Ok(())
    }

    pub(super) fn font_deadline(&self) -> Option<Instant> {
        self.wins
            .values()
            .filter(|ui| ui.dressing.loading_fonts())
            .filter_map(|ui| {
                let load = &ui.dressing.fonts;
                let start = load.started?;
                Some(start + if ui.drawn == 0 && !load.preview { FIRST_FRAME } else { BUDGET })
            })
            .min()
    }

    pub(in crate::ui) fn release_fonts(&mut self) {
        let keep: HashSet<_> = self
            .wins
            .values()
            .filter_map(|ui| ui.dressing.shown.as_ref())
            .flat_map(|d| d.sizes.values())
            .filter_map(|m| m.font.map(|f| f.id))
            .collect();
        let gone = self.fonts.retain_sets(&keep);
        self.terminals.retain_sets(&keep);
        if !gone.is_empty()
            && let Some(gpu) = &mut self.gpu
        {
            gpu.remove_faces(&gone)
        }
    }
}

#[cfg(test)]
mod tests;
