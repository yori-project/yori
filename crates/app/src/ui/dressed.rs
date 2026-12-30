//! Geometry and drawing change together once the fonts are ready.
//! Pictures may arrive later without changing the measurement.
use super::{
    App,
    look_assets::{Answer, Key, Texture},
};
use crate::language::Said;
use crate::model::{layouts::Layout, look::resolve::Backgrounds, theme::Theme};
use std::{collections::HashMap, sync::Arc, time::Instant};

enum Turn {
    Events,
    Frame,
}

#[derive(Default)]
pub(super) struct Dressing {
    pub(super) playback: playback::Playback,
    fonts: fonts::FontLoad,
    pub(super) unpresented: bool,
    pub(super) checked_contrast: super::readable::Checked,
    selected: Option<(Arc<Layout>, u64)>,
    pub shown: Option<Dressed>,
    shown_folder: Option<crate::model::layouts::Folder>,
    sources: Vec<Key>,
    waiting: Vec<Key>,
    shots: Vec<crate::automation::Request>,
    problems: Vec<Said>,
    pub over_budget: bool,
    pub paint_failed: bool,
}

mod fonts;
mod node;
mod playback;
pub(super) use node::AtNode;
pub(super) use node::Scoped;
pub(super) struct Dressed {
    pub active: Option<(super::text::Active, super::text::Set)>,
    pub sizes: Arc<crate::model::blocks::NodeSizes>,
    pub root_id: Option<crate::model::blocks::NodeId>,
    pub nodes: HashMap<crate::model::blocks::NodeId, crate::model::layouts::NodeLook>,
    pub person: Theme,
    pub theme: Theme,
    pub backgrounds: Backgrounds,
    pub pictures: HashMap<crate::model::look::Source, Arc<Texture>>,
}

fn protected(mut person: Theme) -> Theme {
    person.ui.dialog.a = 255;
    person
}

impl super::scene::Look<'_> {
    pub(super) fn protected_theme(&self, scene: &super::scene::Scene) -> Option<Theme> {
        (scene.transparent() && self.dressed.is_none() && self.theme.ui.dialog.a != 255)
            .then(|| protected(self.theme.clone()))
    }

    /// Inline questions can sit directly over a picture, even with a translucent personal pane.
    pub(super) fn personal_panel(
        &self,
        scene: &mut super::scene::Scene,
        rect: crate::model::layout::Rect,
    ) -> Scoped<'_> {
        let own = self.person_look();
        if self.dressed.is_some() || scene.transparent() {
            scene.rect(rect, crate::model::theme::Rgba { a: 255, ..own.theme.ui.pane }, 0.);
        }
        own
    }

    /// A layout must never control how access is granted or mistakes reported.
    pub(super) fn person_look(&self) -> Scoped<'_> {
        let mut look = self.for_region(self.dressed.map_or(self.theme, |d| &d.window.person)).scope(None);
        look.dressed = None;
        look
    }
}

impl Dressing {
    pub(super) fn defer_shot(&mut self, window: crate::model::layout::WindowId, mut shot: crate::automation::Request) {
        shot.body["window"] = serde_json::json!(window.to_string());
        self.shots.push(shot);
    }

    pub fn window_closed(self, window: crate::model::layout::WindowId) {
        for shot in self.shots {
            let _ = shot.reply.send(crate::automation::error(&format!("there's no window `{window}`")));
        }
    }

    pub fn selected(&self) -> bool {
        self.selected.is_some()
    }
    pub fn waiting(&self) -> bool {
        self.loading_fonts() || !self.waiting.is_empty()
    }

    fn select(&mut self, layout: &Arc<Layout>, revision: u64) -> bool {
        if self.selected.as_ref().is_some_and(|(last, r)| *r == revision && Arc::ptr_eq(last, layout)) {
            return false;
        }
        self.playback = Default::default();
        self.unpresented = true;
        self.selected = Some((layout.clone(), revision));
        self.checked_contrast = Default::default();
        self.problems.clear();
        self.over_budget = false;
        self.paint_failed = false;
        self.sources.clear();
        self.waiting.clear();
        true
    }

    fn change(&mut self, mut next: Dressed) {
        // A new layout can use the same name for unrelated pixels.
        for key in &self.waiting {
            if self.shown_folder.as_ref() == Some(&key.folder)
                && let Some(previous) = self.shown.as_ref().and_then(|d| d.pictures.get(&key.source))
            {
                next.pictures.insert(key.source.clone(), previous.clone());
            }
        }
        self.shown_folder = self.sources.first().map(|k| k.folder.clone());
        self.shown = Some(next);
    }

    fn received(&mut self, key: &Key, result: &Answer) -> bool {
        let Some(index) = self.waiting.iter().position(|k| k == key) else { return false };
        self.waiting.remove(index);
        let target = self.shown.as_mut();
        match result {
            Ok(texture) => {
                if let Some(d) = target {
                    d.pictures.insert(key.source.clone(), texture.clone());
                }
            }
            Err(reason) => {
                if let Some(d) = target {
                    d.pictures.remove(&key.source);
                }
                let failure = reason.said(&key.source.path);
                if !self.problems.contains(&failure) {
                    self.problems.push(failure);
                }
            }
        }
        if self.waiting.is_empty() {
            self.plan_playback();
        }
        true
    }
}

impl App {
    /// Called on a new pick as well as on reload. The layout itself changes
    /// immediately, independently of the pictures.
    pub(super) fn dress_window(&mut self, window: crate::model::layout::WindowId) {
        let appearance = Appearance {
            person: &self.theme,
            system_dark: self.system_dark,
            user_themes: &self.user_themes,
            revision: self.assets.revision,
        };
        let dressing = &mut self.wins.entry(window).or_default().dressing;
        dressing.resolve(&self.workspace, appearance);
        dressing.apply_fonts(&mut self.fonts, self.settings.terminal_font_size);
        if dressing.loading_fonts() {
            self.workspace.win_mut().layout.awaiting_fonts = true;
        }
    }
}

pub(super) struct Appearance<'a> {
    pub person: &'a Theme,
    pub system_dark: Option<bool>,
    pub user_themes: &'a [crate::config::UserTheme],
    pub revision: u64,
}

impl Dressing {
    pub(super) fn resolve(&mut self, workspace: &crate::model::workspace::Workspace, appearance: Appearance) {
        let picked = &workspace.win().layout;
        let Appearance { person, system_dark, user_themes, revision } = appearance;
        let Some(layout) = picked.shown.as_ref().filter(|layout| layout.has_look) else {
            if self.selected.is_some() {
                let shots = std::mem::take(&mut self.shots);
                *self = Self { shots, unpresented: true, ..Default::default() };
            }
            return;
        };
        let folder = match picked.showing() {
            crate::model::layouts::scene::NAME => &crate::model::layouts::Folder::Scene,
            name => {
                let Some(folder) = workspace.layout_folder(name) else { return };
                folder
            }
        };
        if !self.select(layout, revision) {
            return;
        }
        let nodes = layout.resolve_looks(person, |choice| self.theme(Some(choice), person, system_dark, user_themes));
        let root = &nodes[layout.root_id()];
        let (theme, backgrounds) = (root.theme.clone(), root.backgrounds.clone());
        let dressed = Dressed {
            active: None,
            sizes: super::chrome::node_sizes(&nodes),
            root_id: Some(layout.root_id().clone()),
            nodes,
            person: protected(person.clone()),
            theme,
            backgrounds,
            pictures: HashMap::new(),
        };
        self.waiting = super::look_assets::requested(folder, revision, dressed.boxes().flat_map(Backgrounds::layers));
        self.sources.clone_from(&self.waiting);
        self.fonts.begin(&dressed, layout, folder, revision);
        self.change(dressed);
    }
}

impl Dressing {
    // A delayed picture swap must not resize terminals a second time.
    pub(super) fn dimensions(&self) -> Option<&Arc<crate::model::blocks::NodeSizes>> {
        self.shown.as_ref().map(|d| &d.sizes)
    }

    #[cfg(any(windows, feature = "harness"))]
    pub(super) fn reload_pictures(&mut self) {
        if let Some(dressed) = &mut self.shown {
            dressed.pictures.clear();
        }
        self.replan();
    }

    fn replan(&mut self) {
        self.playback = Default::default();
        self.waiting.clone_from(&self.sources);
    }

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
        self.plan_pictures();
        let mut shots = Vec::new();
        let changed = self.fonts_turn(now) | self.advance_pictures(now);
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
        let hidden_frame = self.assets.hidden_frame;
        self.assets.due().into_iter().chain(hidden_frame).chain(self.font_deadline()).min()
    }

    fn advance_pictures(&mut self, now: Instant) -> bool {
        let hidden = self.wins.values().all(|ui| ui.occluded);
        // With no visible surface, pace the same upload budget for
        // deferred shots. Unrelated wakes do not start another frame.
        let due = hidden && self.assets.hidden_frame.is_none_or(|at| at <= now);
        let changed = self.picture_step(now, if due { Turn::Frame } else { Turn::Events });
        self.request_next_picture(now);
        if self.assets.uploading()
            && let Some((&window, _)) = self.wins.iter().find(|(_, ui)| !ui.occluded)
        {
            self.redraw_in(window);
        }
        if !hidden || !self.assets.uploading() {
            self.assets.hidden_frame = None;
        } else if due {
            self.assets.hidden_frame = Some(now + self.refresh);
        }
        changed
    }

    fn plan_pictures(&mut self) {
        let Some(gpu) = &self.gpu else { return };
        let keys = self.wins.values().flat_map(|ui| &ui.dressing.sources);
        if self.assets.plan(keys, gpu.device.limits().max_texture_dimension_2d) {
            for ui in self.wins.values_mut() {
                ui.dressing.replan();
            }
        }
    }

    pub(super) fn upload_picture(&mut self) {
        if self.assets.uploading() && self.picture_step(Instant::now(), Turn::Frame) {
            self.list_problems();
            self.measure();
            self.redraw_all();
        }
    }

    fn picture_step(&mut self, now: Instant, turn: Turn) -> bool {
        let wanted = |k: &Key| self.wins.values().any(|ui| ui.dressing.waiting.contains(k));
        let gpu = match turn {
            Turn::Events => None,
            Turn::Frame => self.gpu.as_ref(),
        };
        let Some((key, result)) = self.assets.received(now, wanted, gpu) else { return false };
        let mut changed = false;
        for ui in self.wins.values_mut() {
            changed |= ui.dressing.received(&key, &result);
        }
        changed
    }

    fn request_next_picture(&mut self, now: Instant) {
        if self.assets.due().is_some() {
            return;
        }
        let next = self.wins.values().find_map(|ui| ui.dressing.waiting.first());
        if let Some(key) = next {
            self.assets.request(key.clone(), &self.proxy, now);
        } else {
            self.assets.idle();
        }
    }

    pub(super) fn look_problems(&self) -> Vec<Said> {
        use crate::model::layouts::names::same;
        let mut seen: Vec<&str> = Vec::new();
        let mut problems = Vec::new();
        for (id, view) in self.workspace.windows() {
            let Some(layout) = &view.layout.shown else {
                // Even returning to the built-in layout can require a new window.
                if let Some(problem) = self.wins.get(&id).and_then(|ui| ui.native.granted.notice())
                    && !problems.contains(&problem)
                {
                    problems.push(problem);
                }
                continue;
            };
            let name = view.layout.showing();
            if seen.iter().any(|other| same(name, other)) {
                continue;
            }
            seen.push(name);
            let runtime = self
                .workspace
                .windows()
                .filter(|(_, other)| same(name, other.layout.showing()))
                .filter_map(|(id, _)| self.wins.get(&id))
                .flat_map(|ui| ui.dressing.failures().chain(ui.native.granted.notice()));
            problems.extend(layout.problems(name, runtime));
        }
        problems
    }
}

impl Dressing {
    fn failures(&self) -> impl Iterator<Item = Said> + '_ {
        self.problems.iter().cloned().chain(self.playback.notice.clone()).chain(
            (self.over_budget || self.paint_failed).then(|| crate::language::messages::layouts::paint_limit().into()),
        )
    }
}

#[cfg(test)]
mod tests;
