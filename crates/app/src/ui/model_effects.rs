//! What the model wants done outside it: effects handed to the client
//! thread, sounds played, and agents' notifications shown, withdrawn and
//! clicked. Its own module as the window's side of the model's effects.

use super::{App, notify};
use crate::language::Languages;
use crate::language::Said;
use crate::model::workspace::{Effect, SystemOpen};

impl App {
    /// Whether the window is shown:
    /// not minimised and not hidden (the Mac's Hide), where the platform
    /// can say. Covered, occluded or on another Space still counts as
    /// shown, and so does whether it has the system's focus.
    pub(super) fn note_shown(&mut self) {
        let window = self.ui().surface.as_ref().map(|s| &s.window);
        let minimised = window.and_then(|w| w.is_minimized());
        let visible = window.and_then(|w| w.is_visible());
        self.workspace.win_mut().window_shown = minimised != Some(true) && visible != Some(false);
    }

    /// Hand what the model wants done to the client thread, in order.
    pub(super) fn hand_over_effects(&mut self) {
        self.workspace.render_shown_previews();
        for effect in self.workspace.take_effects() {
            self.dispatch_effect(effect);
        }
        self.flush_config_changes();
        self.write_layout_copies();
        self.follow_layouts();
    }

    fn dispatch_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Resize { pane, size, source } => {
                self.resizes.insert(pane, (size, source));
            }
            Effect::Input { pane, bytes } => {
                self.flush_resize(pane);
                self.bridge.send(Effect::Input { pane, bytes });
            }
            Effect::SystemOpen(SystemOpen::Page(url)) => self.links.open(&url),
            Effect::SystemOpen(SystemOpen::TextFile(path)) => {
                if let Some(argv) = self.links.text_opener(&path) {
                    self.bridge.send(Effect::Open { argv, path });
                }
            }
            Effect::Browser(effect) if effect.is_bridge_effect() => self.bridge.send(Effect::Browser(effect)),
            Effect::Browser(effect) => self.browser_host.apply(effect),
            other => self.bridge.send(other),
        }
    }

    pub(super) fn send_resizes(&mut self) {
        while let Some(&pane) = self.resizes.keys().next() {
            self.flush_resize(pane);
        }
    }

    fn flush_resize(&mut self, pane: crate::model::layout::PaneId) {
        if let Some((size, source)) = self.resizes.remove(&pane)
            && self.workspace.current_resize(pane, size, source)
        {
            self.resizes_sent += 1;
            self.bridge.send(Effect::Resize { pane, size, source });
        }
    }

    fn flush_config_changes(&mut self) {
        if let Some(change) = self.workspace.snippets.take_change()
            && let Err(why) = self.config.change_snippets(change)
        {
            self.workspace.on_snippets_changed(Err(why));
        }
        if let Some(change) = self.workspace.quick_actions.take_change()
            && let Err(why) = self.config.change_quick_actions(change)
        {
            self.workspace.on_quick_actions_changed(Err(why));
        }
    }

    fn write_layout_copies(&mut self) {
        for file in self.workspace.layouts.copies.take_asked() {
            let id = file.id;
            if let Err(why) = self.config.write_layout(file) {
                self.workspace.on_layout_copied(id, Err(why));
            }
        }
    }

    /// Have the files read of the layouts the windows go by, once that is
    /// others than before.
    pub(super) fn follow_layouts(&mut self) {
        let in_use = self.workspace.layouts_in_use();
        if in_use != self.layouts_told && self.config.use_layouts(in_use.clone()) {
            self.layouts_told = in_use;
        }
    }

    /// Play the app's sounds (a settings row's preview):
    /// the workspace has already said which. A harness build counts them
    /// (`state`'s `sounds`) and plays them only through its stand-in.
    pub(super) fn play_sounds(&mut self) {
        for name in self.workspace.sounds.take() {
            // A harness build plays none, or only through its stand-in
            // (`ui/sound.rs`).
            self.sound.play(&name);
        }
    }

    /// Show and withdraw agents' notifications as the model decided: a harness
    /// build has none to show, and counts them.
    pub(super) fn show_notifications(&mut self) {
        let ops = self.workspace.notifications.take();
        if !ops.is_empty() {
            self.notifier.apply(ops);
        }
    }

    /// What the desktop said of a notification.
    pub(super) fn heard_notification(&mut self, heard: notify::Heard) {
        match heard {
            notify::Heard::Clicked { id, token } => {
                self.notifier.forget(id);
                if let Err(why) = self.notification_clicked(id, token.as_deref()) {
                    self.notifier.say(Languages::english(&why));
                }
            }
            notify::Heard::Gone { id } => {
                self.notifier.forget(id);
                self.workspace.notification_gone(id);
            }
            notify::Heard::Shown { id, desktop } => self.workspace.notification_shown_as(id, desktop),
            notify::Heard::Allowed(allowed) => self.notifier.allowed(allowed),
            notify::Heard::Said(why) => self.notifier.say(why),
        }
        self.redraw();
    }

    /// The person clicked notification `id`: the window comes forward (by
    /// `token` on Wayland) and goes to its agent's pane.
    ///
    /// A window opened in the background (`YORI_APP_BACKGROUND`, the
    /// checks' and the harness's) never comes forward: it would take the
    /// focus from the person's own windows, and from the check.
    pub(super) fn notification_clicked(&mut self, id: u64, token: Option<&str>) -> Result<(), Said> {
        let went = self.workspace.notification_clicked(id);
        if let Some(s) = self.ui().surface.as_ref().filter(|_| !self.background)
            && let Err(why) = notify::raise(&s.window, token)
        {
            self.notifier.say(format!("couldn't bring the window forward: {why}"));
        }
        self.redraw();
        went
    }
}
