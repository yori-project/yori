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
    pub person: Theme,
    pub theme: Theme,
    pub backgrounds: Backgrounds,
    pub pictures: HashMap<String, Arc<Texture>>,
}

impl super::scene::Look<'_> {
    /// Inline questions can sit directly over a picture, even with a translucent personal pane.
    pub(super) fn personal_panel(
        &self,
        scene: &mut super::scene::Scene,
        rect: crate::model::layout::Rect,
    ) -> super::scene::Look<'_> {
        let own = self.person_look();
        if self.dressed.is_some() {
            scene.rect(rect, crate::model::theme::Rgba { a: 255, ..own.theme.ui.pane }, 0.);
        }
        own
    }

    /// A layout must never control how access is granted or mistakes reported.
    pub(super) fn person_look(&self) -> super::scene::Look<'_> {
        let mut look = self.for_region(self.dressed.map_or(self.theme, |d| &d.person));
        look.dressed = None;
        look
    }
}

impl Dressing {
    pub fn window_closed(self, window: crate::model::layout::WindowId) {
        for shot in self.shots {
            let _ = shot.reply.send(crate::automation::error(&format!("there's no window `{window}`")));
        }
    }

    pub fn selected(&self) -> bool {
        self.selected.is_some()
    }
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
        self.until = self.waiting().then_some(now + CHANGE_WITHIN);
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
        let Some(name) = self.workspace.layout_folder(picked.showing()) else { return };
        let state = &mut self.wins.entry(window).or_default().dressing;
        if !state.select(layout, revision) {
            return;
        }
        let Some(variants) = &layout.look else { return };
        let mut person = self.theme.clone();
        let choice = variants.in_scheme(person.scheme()).theme.as_ref();
        let mut theme = state.theme(choice, &person, self.system_dark, &self.user_themes);
        let look = variants.in_scheme(theme.scheme());
        let backgrounds = look.resolve(&mut theme);
        let folder = self.paths.config.join("layouts").join(name);
        for path in look.images() {
            if !state.waiting.iter().any(|k| k.path == path) {
                state.waiting.push(Key { folder: folder.clone(), path: path.into(), revision });
            }
        }
        // A translucent personal dialog would expose the layout behind access controls.
        person.ui.dialog.a = 255;
        state.change(Dressed { person, theme, backgrounds, pictures: HashMap::new() }, Instant::now());
    }
}

impl Dressing {
    fn theme(
        &mut self,
        choice: Option<&crate::model::theme_choice::ThemeChoice>,
        person: &Theme,
        system_dark: Option<bool>,
        themes: &[crate::config::UserTheme],
    ) -> Theme {
        match choice {
            None => person.clone(),
            Some(crate::model::theme_choice::ThemeChoice::Named(name)) if !themes.iter().any(|t| t.id == *name) => {
                self.problems.push(
                    crate::language::messages::layouts::layout_theme_missing(crate::language::Theirs::code(
                        crate::model::layouts::shown_word(name),
                    ))
                    .into(),
                );
                person.clone()
            }
            Some(choice) => {
                let (theme, problems) = super::chosen_theme::resolve(choice, system_dark, themes);
                self.problems.extend(problems);
                theme
            }
        }
    }
}

impl App {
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
        self.request_next_picture(now);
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

    fn request_next_picture(&mut self, now: Instant) {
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

#[cfg(test)]
mod tests;
