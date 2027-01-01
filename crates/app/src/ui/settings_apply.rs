//! Settings and themes: the config folder read again and
//! applied, the theme and terminal font followed everywhere at once, and a
//! setting written to `settings.toml`. Its own module as the window's side
//! of the settings.

use super::event_loop::send;
use super::text::Fonts;
use super::user_event::UserEvent;
use super::{App, chosen_theme, form, platform, text};
use crate::config;
use crate::language::messages::{config as config_says, settings as says};
use crate::language::{Said, Theirs};
use crate::model::pane::ScreenSetup;
use crate::model::settings::{Settings, TERMINAL_FONT_SIZES, UI_FONT_SIZES};
use crate::model::theme::{Scheme, Theme};
use crate::model::theme_choice::ThemeChoice;
use crate::model::workspace::AgentSounds;

/// `family` isn't installed: what the settings tab and the footer say.
pub(super) fn font_missing(family: &str) -> Said {
    let why = config_says::no_font(Theirs::name(family), Theirs::name(text::BUNDLED_MONO));
    config_says::of_file(Theirs::path("settings.toml"), why).into()
}

impl App {
    /// What the config folder's thread says: it was read again, or a
    /// change was written to it.
    pub(super) fn heard_config(&mut self, notice: config::Notice) {
        match notice {
            config::Notice::Loaded(loaded) => self.apply_config(*loaded),
            // The settings tab shows them on either way: nothing to draw.
            config::Notice::UsageReports(confirmed) => {
                self.settings.usage_reports = confirmed;
                self.reporting.follow(&self.settings);
            }
            config::Notice::Saved { id, result } => self.saved(id, result),
            config::Notice::SnippetsChanged(result) => {
                self.workspace.on_snippets_changed(result);
                self.redraw_all();
            }
            config::Notice::QuickActionsChanged(result) => {
                self.workspace.on_quick_actions_changed(result);
                self.redraw_all();
            }
            config::Notice::IconAdded(result) => {
                let draft = self.workspace.quick_actions.pending_icon_draft.take();
                self.workspace.on_action_icon_added(result, draft);
                self.redraw_all();
            }
            config::Notice::LayoutWritten(id, result) => {
                self.workspace.on_layout_copied(id, result);
                self.redraw_all();
            }
            config::Notice::LayoutWriteDone(finish) => {
                finish();
                self.redraw_all();
            }
            config::Notice::LanguageFile(file) => {
                self.workspace.open_language_file(file);
                self.redraw_all();
            }
        }
    }

    /// The config folder was read again: apply what it says.
    pub(super) fn apply_config(&mut self, loaded: config::Loaded) {
        self.config_problems = loaded.problems;
        self.user_themes = loaded.themes;
        self.workspace.keymap = loaded.keymap;
        self.workspace.snippets.list = loaded.snippets;
        self.workspace.quick_actions_loaded(loaded.quick_actions, loaded.action_icons);
        let mut themes: Vec<(String, String)> =
            vec![("dark".into(), Theme::dark().name), ("light".into(), Theme::light().name)];
        themes.extend(self.user_themes.iter().map(|t| (t.id.clone(), t.theme.name.clone())));
        self.workspace.themes = themes;
        self.use_languages(loaded.languages);
        self.workspace.layouts_read(loaded.layouts);
        self.finish_bridge_switches();
        // Window titles, which only follow the model's version, say it too.
        self.workspace.version += 1;
        let old = std::mem::replace(&mut self.settings, loaded.settings);
        self.settings_changed(&old);
    }

    /// The settings changed from `old`: the window and every pane follow at once.
    fn settings_changed(&mut self, old: &Settings) {
        // The window and the key encoder (which reads `self.settings` for
        // each key) change together, before any other key is handled.
        self.tell_option_as_alt();
        self.workspace.local_echo = self.settings.local_echo;
        self.workspace.keep_terminals = self.settings.keep_terminals;
        self.workspace.open_links_in = self.settings.open_links_in;
        self.workspace.set_folder_mode(self.settings.folder_mode);
        self.workspace.editor = self.settings.editor.clone();
        self.workspace.agent = self.settings.agent.clone();
        self.workspace.bell_sound = self.settings.bell();
        self.workspace.echo.voice = self.settings.echo_voice.clone();
        if self.workspace.mic.device != self.settings.mic_device {
            self.workspace.mic.device = self.settings.mic_device.clone();
            if self.workspace.mic.toggled_on && self.workspace.mic.capture_open {
                self.workspace.mic.push_capture(crate::model::mic::MicCommand::OpenStream {
                    device: self.workspace.mic.device.clone(),
                });
            } else if self.workspace.mic.testing_meter {
                self.workspace.mic.push_capture(crate::model::mic::MicCommand::OpenTestMeter {
                    device: self.workspace.mic.device.clone(),
                });
            }
        }
        self.workspace.agent_sounds = AgentSounds::from(&self.settings);
        self.workspace.sounds.choices.follow(&self.settings);
        self.reporting.follow(&self.settings);
        if old.notify != self.settings.notify {
            self.workspace.set_notify(self.settings.notify);
        }
        if !old.terminal_font.eq_ignore_ascii_case(&self.settings.terminal_font)
            || !self.fonts.family(text::Face::Mono).eq_ignore_ascii_case(&self.settings.terminal_font)
                && self.font_problem.is_none()
        {
            self.load_mono();
        }
        self.fonts.set_ui(self.settings.ui_font);
        self.apply_theme();
    }

    /// Tell the window which Option keys are Alt, when it isn't told yet.
    pub(super) fn tell_option_as_alt(&mut self) {
        if self.ui().surface.is_none() {
            return;
        }
        if self.told_option_as_alt != Some(self.settings.option_as_alt) {
            for window in self.os_windows() {
                platform::set_option_as_alt(window, self.settings.option_as_alt);
            }
            self.told_option_as_alt = Some(self.settings.option_as_alt);
        }
    }

    /// Use the theme the settings choose, everywhere at once: the window,
    /// and every pane's defaults, palette and answers.
    fn apply_theme(&mut self) {
        self.assets.revision += 1;
        let (theme, problems) = chosen_theme::resolve(&self.settings.theme, self.system_dark, &self.user_themes);
        self.theme = theme;
        self.theme_problems = problems;
        self.workspace.use_look(super::chrome::look_numbers(&self.theme));
        self.list_problems();

        self.workspace.refresh_jump();
        self.measure();
        self.rebuild();
        self.redraw_all();
    }

    /// What is wrong with saving the windows changed: `None` once nothing is.
    pub(super) fn heard_saver(&mut self, problem: Option<Said>) {
        self.saving_problem = problem;
        self.list_problems();
    }

    /// Everything that's wrong, for the sidebar's footer.
    pub(super) fn list_problems(&mut self) {
        let mut all = self.launch_problems.clone();
        all.extend(self.saving_problem.iter().cloned());
        all.extend(self.config_problems.iter().cloned());
        all.extend(self.theme_problems.iter().cloned());
        all.extend(self.font_problem.iter().cloned());
        all.extend(self.look_problems());
        self.workspace.problems = all;
    }

    pub(super) fn window_theme(&self) -> &Theme {
        self.ui().dressing.shown.as_ref().map_or(&self.theme, |d| &d.theme)
    }

    /// Refresh only windows whose answers or colours actually changed.
    pub(super) fn setup_screen(&mut self) {
        let window = self.workspace.layout.current();
        let Some(ui) = self.wins.get(&window) else { return };
        let theme = ui.dressing.shown.as_ref().map_or(&self.theme, |d| &d.theme);
        let setup = self.screen_setup(theme, ui.scale, self.personal_cell());
        if self.workspace.win().screen_setup != setup
            && let Some(surface) = &ui.surface
        {
            platform::set_window_theme(&surface.window, theme.scheme() == Scheme::Dark);
        }
        use crate::model::blocks::Block;
        let mut nodes = std::collections::HashMap::new();
        if let Some(dressed) = &ui.dressing.shown {
            for (id, node) in &dressed.nodes {
                if !matches!(node.block, Some(Block::Terminal | Block::Panes)) {
                    continue;
                }
                let cell = dressed.set(id).map_or_else(|| self.personal_cell(), |set| set.cell);
                nodes.insert(id.clone(), self.screen_setup(&node.theme, ui.scale, cell));
            }
        }
        self.workspace.set_node_screens(setup, nodes);
    }

    fn screen_setup(&self, theme: &Theme, scale: f64, cell: (f32, f32)) -> ScreenSetup {
        let px = |v: f32| (f64::from(v) * scale).round().max(1.0) as u32;
        ScreenSetup {
            colors: theme.look.default_colors(),
            cursor: Some((self.settings.cursor_style, self.settings.cursor_blink)),
            clipboard_writes: self.settings.clipboard_writes,
            answers: Some(yori_vt::Answers {
                scheme: match theme.scheme() {
                    Scheme::Dark => yori_vt::ColorScheme::Dark,
                    Scheme::Light => yori_vt::ColorScheme::Light,
                },
                cell_pixels: (px(cell.0), px(cell.1)),
                version: format!("yori {}", yori_version::stamped!()),
            }),
        }
    }

    /// The OS's appearance changed (or became known).
    pub(super) fn system_appearance(&mut self, dark: Option<bool>) {
        if self.system_dark != dark {
            self.system_dark = dark;
            let follows_system = self
                .workspace
                .windows()
                .any(|(_, view)| view.layout.shown.as_ref().is_some_and(|layout| layout.follows_system()));
            if self.settings.theme == ThemeChoice::System || follows_system {
                self.apply_theme();
            }
        }
    }

    /// Find the terminal font the settings name, on a thread of its own;
    /// one at a time (a newer choice is looked for when it's done).
    fn load_mono(&mut self) {
        if self.mono_loading {
            return;
        }
        self.mono_loading = true;
        let family = self.settings.terminal_font.clone();
        let proxy = self.proxy.clone();
        let spawned = std::thread::Builder::new().name("yori-app-font".into()).spawn(move || {
            send(&proxy, UserEvent::Mono(Fonts::find_mono(&family)));
        });
        if spawned.is_err() {
            self.mono_loading = false;
        }
    }

    pub(super) fn mono_loaded(&mut self, faces: text::MonoFaces) {
        self.mono_loading = false;
        let family = faces.family().to_string();
        if !family.eq_ignore_ascii_case(&self.settings.terminal_font) {
            // The setting changed meanwhile.
            self.load_mono();
            return;
        }
        let found = self.fonts.set_mono(faces);
        self.font_problem = (!found).then(|| font_missing(&family));
        self.apply_theme();
    }

    /// Write `key = value` to `settings.toml` (the settings tab, Jump
    /// anywhere's themes): it applies once written, and only then says saved.
    pub(super) fn save_setting(&mut self, key: &str, value: toml::Value) -> Result<u64, Said> {
        if key == "agent" && !self.workspace.preferred_agent_asked {
            self.workspace.preferred_agent_asked = true;
            self.workspace.layout_changed = true;
        }
        self.settings_status = None;
        self.redraw();
        let turns_reports_off = key == "usage_reports" && value.as_bool() == Some(false);
        if turns_reports_off {
            self.reporting.turn_off();
        }
        match self.config.set(key, value) {
            Ok(id) => {
                self.saving += 1;
                if turns_reports_off {
                    self.reporting.turning_off_by(id);
                }
                Ok(id)
            }
            Err(why) => {
                self.settings_status = Some(form::SaveOutcome::NotSaved(says::not_saved(why.clone()).into()));
                Err(why)
            }
        }
    }

    pub(super) fn saved(&mut self, id: u64, result: Result<(), Said>) {
        self.saving = self.saving.saturating_sub(1);
        self.reporting.written(id);
        let failed = result.err().map(|why| Said::from(says::not_saved(why)));
        self.settings_status = Some(failed.clone().map_or(form::SaveOutcome::Saved, form::SaveOutcome::NotSaved));
        // A failure says so wherever the person is: the sidebar's footer
        // too, not only the settings tab.
        if let Some(why) = &failed {
            self.workspace.say(why.clone());
        }
        // A theme picked in Jump anywhere: the card closes once that write
        // (by its id, not another change's) is saved, or says why it wasn't.
        if let Some((_, target)) = self.theme_pick.take_if(|(pick, _)| *pick == id) {
            match failed {
                None => {
                    self.workspace.used(target);
                    self.workspace.win_mut().jump = None;
                }
                Some(why) => {
                    if let Some(jump) = self.workspace.win_mut().jump.as_mut() {
                        jump.message = Some(why);
                    }
                }
            }
        }
        self.redraw();
    }

    /// A choice in the settings form.
    pub(super) fn choose(&mut self, key: &'static str, choice: form::Choice) {
        let value = match choice {
            // Echo's voice, picked: heard once, in that voice.
            form::Choice::Word(w) if key == "echo_voice" => {
                self.workspace.echo_preview((w != "system").then(|| w.clone()));
                toml::Value::String(w)
            }
            // A sound row's choice (the bell's, an agent's), clicked: heard
            // once, chosen already or not, and counted as any sound is.
            form::Choice::Word(w) => {
                self.workspace.preview_choice(key, &w);
                toml::Value::String(w)
            }
            form::Choice::Switch(on) => toml::Value::Boolean(on),
            form::Choice::Step(step) => {
                let (now, (lo, hi)) = match key {
                    "terminal_font_size" => (self.settings.terminal_font_size, TERMINAL_FONT_SIZES),
                    _ => (self.settings.ui_font_size, UI_FONT_SIZES),
                };
                let next = (now + step).round().clamp(lo, hi);
                if next == now {
                    return;
                }
                toml::Value::Integer(next as i64)
            }
        };
        let _ = self.save_setting(key, value);
    }

    /// `theme.switch`: written to `settings.toml`, and applied once it is.
    pub(super) fn switch_theme(&mut self, id: &str) -> Result<u64, Said> {
        let choice = ThemeChoice::parse(id).ok_or_else(|| says::no_theme(Theirs::typed(id)))?;
        if let ThemeChoice::Named(name) = &choice
            && !self.user_themes.iter().any(|t| &t.id == name)
        {
            return Err(says::no_theme(Theirs::typed(name)).into());
        }
        self.save_setting("theme", toml::Value::String(choice.id()))
    }
}
