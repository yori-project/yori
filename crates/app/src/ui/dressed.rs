//! Keep the last complete look until the next pictures have arrived. A
//! deadline also lets a window show the rest while a slow picture loads.
use super::{
    App,
    look_assets::{Answer, Key, Texture},
};
use crate::language::Said;
use crate::model::{layouts::Layout, look::resolve::Backgrounds, theme::Theme};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

const CHANGE_WITHIN: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Dressing {
    selected: Option<(Arc<Layout>, u64)>,
    pub shown: Option<Dressed>,
    next: Option<Dressed>,
    until: Option<Instant>,
    waiting: Vec<Key>,
    pub shots: Vec<crate::automation::Request>,
    problems: Vec<Said>,
    pub over_budget: bool,
}

pub(super) struct Dressed {
    pub theme: Theme,
    pub backgrounds: Backgrounds,
    pub pictures: HashMap<String, Arc<Texture>>,
}

impl Dressing {
    pub fn waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    fn select(&mut self, layout: &Arc<Layout>, revision: u64) -> bool {
        if self.selected.as_ref().is_some_and(|(last, r)| *r == revision && Arc::ptr_eq(last, layout)) {
            return false;
        }
        self.selected = Some((layout.clone(), revision));
        self.problems.clear();
        self.over_budget = false;
        self.waiting.clear();
        true
    }

    fn change(&mut self, dressed: Dressed, now: Instant) {
        self.until = self.waiting().then_some(self.until.unwrap_or(now + CHANGE_WITHIN));
        self.next = Some(dressed);
        self.swap(now);
    }

    fn swap(&mut self, now: Instant) -> bool {
        if self.next.is_none() || self.until.is_some_and(|due| now < due) {
            return false;
        }
        self.shown = self.next.take();
        self.until = None;
        true
    }

    fn received(&mut self, key: &Key, result: &Answer, now: Instant) -> bool {
        let Some(index) = self.waiting.iter().position(|k| k == key) else { return false };
        self.waiting.remove(index);
        match result {
            Ok(texture) => {
                if let Some(d) = self.next.as_mut().or(self.shown.as_mut()) {
                    d.pictures.insert(key.path.clone(), texture.clone());
                }
            }
            Err(reason) => self.problems.push(reason.said(&key.path)),
        }
        if !self.waiting() {
            self.until = None;
        }
        self.swap(now) || self.next.is_none()
    }
}

impl App {
    /// Called on a new pick as well as on reload. The layout itself changes
    /// immediately, independently of the pictures.
    pub(super) fn dress_window(&mut self, window: crate::model::layout::WindowId) {
        let Some(view) = self.workspace.view_of(window) else { return };
        let picked = &view.layout;
        let revision = self.assets.revision;
        let Some(layout) = picked.shown.as_ref().filter(|layout| layout.look.is_some()) else {
            if let Some(ui) = self.wins.get_mut(&window)
                && ui.dressing.selected.is_some()
            {
                let shots = std::mem::take(&mut ui.dressing.shots);
                ui.dressing = Dressing { shots, ..Default::default() };
            }
            return;
        };
        let state = &mut self.wins.entry(window).or_default().dressing;
        if !state.select(layout, revision) {
            return;
        }
        let Some(variants) = &layout.look else { return };
        let mut theme = self.theme.clone();
        let look = variants.in_scheme(theme.scheme());
        let backgrounds = look.resolve(&mut theme);
        let Some(name) = self.workspace.layout_folder(picked.showing()) else { return };
        let folder = self.paths.config.join("layouts").join(name);
        for path in look.images() {
            if !state.waiting.iter().any(|k| k.path == path) {
                state.waiting.push(Key { folder: folder.clone(), path: path.into(), revision });
            }
        }
        state.change(Dressed { theme, backgrounds, pictures: HashMap::new() }, Instant::now());
    }

    pub(super) fn pictures_turn(&mut self, now: Instant) -> Option<Instant> {
        let mut changed = false;
        let mut shots = Vec::new();
        for ui in self.wins.values_mut() {
            changed |= ui.dressing.swap(now);
        }
        while let Some((key, result)) = self.assets.received(now) {
            for ui in self.wins.values_mut() {
                changed |= ui.dressing.received(&key, &result, now);
            }
        }
        if let Some(gpu) = &mut self.gpu
            && self.assets.due().is_none()
        {
            let next = self.wins.values().find_map(|ui| ui.dressing.waiting.first());
            if let Some(key) = next {
                self.assets.request(key.clone(), gpu, &self.proxy, now);
            } else {
                self.assets.idle();
                if !self.wins.values().any(|ui| ui.dressing.shown.is_some()) {
                    gpu.drop_paint();
                }
            }
        }
        for ui in self.wins.values_mut().filter(|ui| !ui.dressing.waiting()) {
            shots.append(&mut ui.dressing.shots)
        }
        if changed {
            self.list_problems();
            self.measure();
            self.redraw_all();
        }
        for shot in shots {
            self.automation(shot);
        }
        self.wins.values().filter_map(|ui| ui.dressing.until).chain(self.assets.due()).min()
    }

    pub(super) fn look_problems(&self) -> impl Iterator<Item = Said> + '_ {
        self.wins.values().flat_map(|ui| {
            let d = &ui.dressing;
            d.problems
                .iter()
                .cloned()
                .chain(d.over_budget.then(|| crate::language::messages::layouts::paint_limit().into()))
        })
    }
}
