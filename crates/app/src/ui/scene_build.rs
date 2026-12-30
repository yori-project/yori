//! The scene for the model as it is now: the shown panes' frames brought
//! up to date and shaped, the look gathered and the frame built, and the
//! window measured for the model. Its own module as what each frame draws
//! from.

use super::drag::Drag;
use super::scene::{Look, Scene};
use super::{App, Field, FieldFor, files, form, scene, terminal, viewer, windows};
use crate::model::layout::Rect;
use crate::model::workspace::Section;
use std::time::{Duration, Instant};

/// The longest a program may hold the frame (synchronized output).
const HOLD_LIMIT: Duration = Duration::from_secs(1);

impl App {
    /// The viewer's find field, while it's open on the viewer shown.
    fn find_field<'a>(&self, ui: &'a windows::WinUi) -> Option<viewer::FindField<'a>> {
        match &ui.field {
            Some(Field { what: FieldFor::Find(pane), text, .. })
                if self.workspace.shown_viewer().map(|(p, _)| p) == Some(*pane) =>
            {
                Some(viewer::FindField { text: text.as_str() })
            }
            _ => None,
        }
    }

    /// The scene for the model as it is now.
    pub(super) fn build(&mut self) -> Scene {
        self.build_for(self.ui().native.granted.kind)
    }

    pub(super) fn build_for(&mut self, kind: crate::model::layouts::window::WindowKind) -> Scene {
        #[cfg(feature = "harness")]
        {
            self.ui_mut().picture_frames.scene_builds += 1;
        }
        super::sidebar::note::measure(&mut self.workspace, self.settings.ui_font_size, &mut self.fonts);
        // The rows as laid out now: a pin kept at their top follows its row.
        self.workspace.settle_sidebar_anchor();
        // This window's own, borrowed apart from the fonts the scene uses.
        static NONE: std::sync::OnceLock<windows::WinUi> = std::sync::OnceLock::new();
        let ui = self.wins.get(&self.ui_current).unwrap_or_else(|| NONE.get_or_init(windows::WinUi::default));
        let header = self.workspace.settings_tab.map(|_| self.settings_header());
        let look = Look {
            languages: &self.workspace.languages,
            theme: ui.dressing.shown.as_ref().map_or(&self.theme, |d| &d.theme),
            dressed: ui.dressing.shown.as_ref().map(|d| d.root()),
            mono_size: self.settings.terminal_font_size,
            ui_size: self.settings.ui_font_size,
            cell: self.personal_cell(),
            platform: self.platform,
            focused: ui.focused,
            hover: ui.hover.clone(),
            hover_in: ui.hover_in.clone(),
            pointer: ui.pointer,
            terminals: &self.terminals,
            blink_on: self.blink_on(Instant::now()),
            dragging: self.strip_drag(),
            form: header.as_ref().map(|(file, status, saving)| form::Form {
                settings: &self.settings,
                themes: &self.workspace.themes,
                status: status.as_ref(),
                saving: *saving,
                editing: self.font_field.as_deref(),
                file,
                problems: &self.workspace.problems,
                agents: installed_agents(&self.workspace),
                voices: self.workspace.echo.voices(),
                quick_drag: match &ui.drag {
                    Some(Drag::QuickAction(held)) if held.moved() => Some(&**held),
                    _ => None,
                },
            }),
            files: files_editing(ui),
            find: self.find_field(ui),
            link: ui.link.as_ref(),
        };
        let scene = scene::build_at_scale(&self.workspace, &look, &mut self.fonts, ui.scale as f32, ui.drawing(kind));
        self.check_text(&scene);
        self.note_paint_cost(&scene);
        self.keep_what_was_drawn(&scene);
        scene
    }

    fn settings_header(&self) -> (String, Option<form::SaveOutcome>, bool) {
        let w = &self.workspace;
        match w.settings_section {
            Section::Layouts => {
                let name = w.win().layout.showing();
                let path = if w.editable_layout() { format!("layouts/{name}/layout.json") } else { "layouts".into() };
                let file = super::event_loop::config_file_shown(&self.paths, &path);
                let status = w.layouts.copies.editor.outcome.as_ref().map(form::SaveOutcome::of);
                (file, status, w.editing_layout())
            }
            Section::Snippets => (
                self.snippets_file.clone(),
                w.snippets.said.as_ref().map(form::SaveOutcome::of),
                w.snippets.is_writing(),
            ),
            Section::QuickActions => (
                self.quick_actions_file.clone(),
                quick_actions_outcome(w.quick_actions.wrote()),
                w.quick_actions.is_writing(),
            ),
            _ => (self.settings_file.clone(), self.settings_status.clone(), self.saving > 0),
        }
    }

    fn note_paint_cost(&mut self, scene: &Scene) {
        if scene.snapshots() && self.gpu.as_mut().is_some_and(super::gpu::Gpu::slow_blur) {
            self.workspace.say_in(self.ui_current, crate::language::messages::layouts::blur_slow());
        }
        if scene.over_budget != self.ui().dressing.over_budget {
            self.ui_mut().dressing.over_budget = scene.over_budget;
            self.list_problems();
        }
    }

    /// What drawing `scene` settled, kept in the model: each scrolled
    /// view held within what there is.
    fn keep_what_was_drawn(&mut self, scene: &Scene) {
        // How far the strip really scrolled: held within what there is,
        // and so the selected tab is in view.
        self.workspace.win_mut().strip_scroll = scene.strip_scroll;
        self.workspace.win_mut().sidebar_fields = scene.sidebar_fields;
        if let Some(overlay) = scene.layout_overlay {
            let editor = &mut self.workspace.layouts.copies.editor;
            editor.live = true;
            editor.scroll = overlay.body.offset;
            editor.menu_scroll = overlay.menu.map_or(0., |menu| menu.offset);
        }
        self.settle_settings(scene);
        if let Some(drawn) = &scene.quick_actions {
            self.workspace.quick_actions.panel_scroll = drawn.panel_scroll.0;
            self.workspace.quick_actions.panel_covers = drawn.covers;
        }
        // The chat panel's list, held within what there is.
        if let Some((most, _)) = scene.chat_most {
            self.workspace.chat_scroll(0.0, most);
        }
        if let Some((most, _)) = scene.shells_most {
            self.workspace.shells_scroll(0.0, most);
        }
        // A person card closes with the avatar it was drawn at.
        if scene.person_card_lost {
            self.workspace.close_person_card();
        }
        self.settle_more_menu(scene);
        self.settle_group_menu(scene);
        // The Agents view's rows, held within what there is.
        if let Some(drawn) = &scene.agents {
            self.workspace.agents_view.scroll = drawn.scroll;
        }
        self.settle_previews(scene);
    }

    /// The settings tab's sections, held within what there is.
    fn settle_settings(&mut self, scene: &Scene) {
        if let Some(scroll) = scene.machines_scroll {
            self.workspace.machine_settings.scroll = scroll;
            self.workspace.machine_settings.reveal = None;
        }
        if let Some(drawn) = scene.app_settings {
            self.workspace.settings_scroll = drawn.scroll;
            self.workspace.settings_page = drawn.view;
            self.workspace.settings_most = (drawn.total - drawn.view).max(0.0);
        }
        // The snippets' form, the fields' room for their text.
        if let Some(draft) = &mut self.workspace.snippets.draft {
            for drawn in &scene.snippet_fields {
                draft.input_mut(drawn.field).drawn(drawn.room);
                draft.reveal = false;
            }
        }
    }

    /// The Markdown previews: how each was laid out, and drawn again where
    /// that moved it to a match.
    fn settle_previews(&mut self, scene: &Scene) {
        let mut moved = false;
        for drawn in &scene.markdown {
            if let Some(v) = self.workspace.viewers.get_mut(&drawn.pane) {
                moved |= drawn.keep_in(v);
            }
        }
        if moved {
            self.redraw();
        }
    }

    /// Close a quick-actions popover when its trigger is no longer drawn
    /// (the row or pane went, or room returned for every action inline).
    fn settle_more_menu(&mut self, scene: &Scene) {
        let Some(anchor) = self.workspace.win().quick_more.as_ref().map(|m| &m.from) else { return };
        let still_drawn =
            scene.hits.iter().any(|h| matches!(&h.target, scene::Target::MoreActions(a, _) if a == anchor));
        if !still_drawn {
            self.workspace.close_more_menu();
        }
    }

    /// Close a quick action group dropdown when its trigger is no longer drawn,
    /// or keep its anchor rect in sync when the button moves.
    fn settle_group_menu(&mut self, scene: &Scene) {
        let Some((id, at)) = self.workspace.win().quick_group.as_ref().map(|m| (m.id.clone(), m.at.clone())) else {
            return;
        };
        let anchor = self.workspace.win().quick_group.as_ref().map(|menu| menu.anchor).unwrap_or_default();
        let far = |rect: &Rect| (rect.x - anchor.x).abs() + (rect.y - anchor.y).abs();
        // Two lists can have its row: the menu stays by the one it opened at.
        let buttons = scene.hits.iter().filter_map(|h| match &h.target {
            scene::Target::QuickGroup(gid, gat, rect) if *gid == id && *gat == at => Some(*rect),
            _ => None,
        });
        let found = buttons.min_by(|a, b| far(a).total_cmp(&far(b)));
        match found {
            Some(rect) => {
                if let Some(menu) = self.workspace.win_mut().quick_group.as_mut() {
                    menu.anchor = rect;
                }
            }
            None => self.workspace.close_group_menu(),
        }
    }

    /// Bring the shown panes' frames up to date and shape what changed;
    /// let go of a frame a program has held too long.
    pub(super) fn prepare(&mut self) {
        self.sync_viewer_surfaces();
        let now = Instant::now();
        for (id, _) in self.workspace.pane_rects() {
            if let Some(p) = self.workspace.panes.get_mut(&id)
                && p.screen.render_hold().is_some_and(|since| now.duration_since(since) >= HOLD_LIMIT)
            {
                p.screen.end_render_hold();
            }
        }
        self.fonts.set_region(self.workspace.languages.font_region());
        let metrics = terminal::Metrics {
            cell: self.personal_cell(),
            size: self.settings.terminal_font_size,
            fonts: self.fonts.generation(),
        };
        let prepared = self.terminals.prepare(&mut self.workspace, &mut self.fonts, metrics);
        self.hold_due = prepared.holds.into_iter().min().map(|since| since + HOLD_LIMIT);
        self.provisional = prepared.provisional;
        self.mark_link_as_shown();
    }

    /// Hit-testing follows what's drawn: build the scene again after a change.
    pub(super) fn rebuild(&mut self) {
        if !self.layout_in_transition() {
            self.ui_mut().scene = self.build();
        }
    }

    /// A click on an old control must never be converted with the pending tree.
    pub(super) fn layout_in_transition(&self) -> bool {
        let ui = self.ui();
        ui.dressing.loading_fonts()
            || ui.dressing.unpresented
            || ui.presented_layout != self.workspace.win().layout.presentation
    }

    /// Measure the window for the model.
    /// Every window's: a font or theme change sizes the panes of windows
    /// not drawn yet too. Only changes relay anything out.
    pub(super) fn measure(&mut self) {
        self.keep_window_buttons_seated();
        let here = self.ui_current;
        let dressed = self.wins.values().any(|ui| ui.dressing.selected());
        for w in self.workspace.layout.windows().to_vec() {
            self.workspace.enter(w);
            self.dress_window(w);
            if self.wins[&w].dressing.loading_fonts() {
                continue;
            }
            self.setup_screen();
            self.workspace.measure_lists();
            let theme = self.wins.get(&w).and_then(|ui| ui.dressing.shown.as_ref()).map_or(&self.theme, |d| &d.theme);
            if self.workspace.win().layout.shown.is_some() {
                let dressing = &self.wins[&w].dressing;
                self.workspace.measure_layout(super::chrome::look_numbers(theme), dressing.dimensions());
            }
            let g = scene::geometry(&self.workspace, theme, self.personal_cell());
            self.workspace.set_geometry(g);
        }
        self.workspace.enter(here);
        if dressed {
            self.release_fonts()
        }
        if dressed || self.wins.values().any(|ui| ui.dressing.selected()) {
            self.list_problems();
        }
    }
}

fn inline_field(f: &Field) -> files::InlineEntryField<'_> {
    files::InlineEntryField {
        text: f.text.as_str(),
        caret: f.text.caret(),
        selected: f.text.is_start_selected(),
        error: f.error.as_ref(),
    }
}

fn files_editing(ui: &windows::WinUi) -> files::Editing<'_> {
    files::Editing {
        renaming: match &ui.field {
            Some(Field { what: FieldFor::Rename(_, group), text, .. }) => Some((*group, text.as_str())),
            _ => None,
        },
        renaming_entry: match &ui.field {
            Some(f @ Field { what: FieldFor::RenameEntry { at, .. }, .. }) => Some((at, inline_field(f))),
            _ => None,
        },
        new_entry: match &ui.field {
            Some(f @ Field { what: FieldFor::NewEntry { machine, pin, parent, folder }, .. }) => {
                Some(files::NewEntryField {
                    machine,
                    pin: *pin,
                    parent: parent.as_str(),
                    folder: *folder,
                    field: inline_field(f),
                })
            }
            _ => None,
        },
        dragging: match &ui.drag {
            Some(Drag::Pin(_, pin, _, true)) => Some((*pin, ui.pin_over)),
            _ => None,
        },
        drop_highlight: ui.entry_drop.as_ref().or(ui.os_drop.as_ref()).map(|d| &d.highlight),
        line: ui.pin_line,
    }
}

fn quick_actions_outcome(wrote: Option<&Result<(), String>>) -> Option<form::SaveOutcome> {
    wrote.map(|r| match r {
        Ok(()) => form::SaveOutcome::Saved,
        Err(why) => form::SaveOutcome::NotSaved(crate::language::Said::AsSent(format!("couldn't save: {why}"))),
    })
}

/// The settings form's agents, as id and name: only those installed on
/// this machine, once its look is back; every one until then.
fn installed_agents(w: &crate::model::workspace::Workspace) -> Vec<(String, String)> {
    let found = w.installs.of(w.machines.local_id());
    w.catalog.agents().filter(|e| found.is_none_or(|i| i.has(e))).map(|e| (e.id.clone(), e.name.clone())).collect()
}
