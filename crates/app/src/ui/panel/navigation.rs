use super::*;
use crate::model::layout::WindowId;
use crate::panel::{Aftermath, Delivery, browser::Intent};
impl App {
    /// Follow the Settings pane even when a tab moves between windows.
    pub(in crate::ui) fn sync_extensions(&mut self) {
        if !crate::panel::SUPPORTED {
            return;
        }
        let w = &self.workspace;
        let pane = w.settings_tab.filter(|_| w.settings_section == crate::model::workspace::Section::Extensions);
        let changes: Vec<_> = w
            .windows()
            .filter_map(|(id, window)| {
                let shown = pane.is_some_and(|p| w.layout.active_in(id).is_some_and(|t| t.stored_focus() == p));
                let browser = &window.panel.browser;
                let wanted = shown && browser.wanted.is_some() && browser.loading.is_none();
                (shown != browser.open || wanted).then_some((id, shown))
            })
            .collect();
        if changes.is_empty() {
            return;
        }
        let current = self.workspace.layout.current();
        for (id, shown) in changes {
            self.enter_window(id);
            if self.ui_current != id {
                continue;
            }
            self.panel_blur();
            if shown {
                self.enter_extensions();
            } else {
                self.workspace.win_mut().panel.exit_browser();
            }
            self.redraw();
        }
        self.enter_window(current);
        self.measure();
    }

    fn enter_extensions(&mut self) {
        self.font_field = None;
        self.workspace.settings_scroll = 0.;
        if self.workspace.win().panel.removing {
            self.apply_panel_action(Hit::Cancel);
        }
        let panel = &mut self.workspace.win_mut().panel;
        if !panel.browser.open {
            panel.browser.was_visible = panel.visible;
        }
        panel.browser.open = true;
        panel.visible = true;
        self.panel_action(Hit::Browse(Nav::Refresh));
    }

    /// Jump anywhere lists what was read last until this arrives.
    pub(in crate::ui) fn read_installed_extensions(&self) {
        if !crate::panel::SUPPORTED {
            return;
        }
        let proxy = self.proxy.clone();
        let read = move || {
            event_loop::send(&proxy, UserEvent::Extensions(crate::panel::installed()));
        };
        if let Err(why) = std::thread::Builder::new().name("extension-names".into()).spawn(read) {
            eprintln!("yori-app: cannot list installed extensions: {why}");
        }
    }

    /// Leaving the list closes Settings; a new page starts at its top.
    pub(super) fn follow_catalogue_action(&mut self, was_open: bool, hit: Hit) {
        let open = self.workspace.win().panel.browser.open;
        if was_open && !open {
            self.leave_settings();
        } else if open && !stays_in_place(hit) {
            self.workspace.settings_scroll = 0.;
        }
    }

    fn leave_settings(&mut self) {
        if let Err(why) = self.workspace.close_settings_page() {
            self.workspace.say(why);
        }
        self.measure();
    }

    /// A worker's reply for the panel in `window`, and what follows from it.
    pub(in crate::ui) fn panel_replied(&mut self, window: WindowId, reply: Delivery) {
        let back = self.workspace.layout.current();
        self.enter_window(window);
        if self.workspace.layout.current() != window {
            return;
        }
        match self.workspace.win_mut().panel.receive(reply) {
            Some(Aftermath::LeaveSettings) => self.leave_settings(),
            Some(Aftermath::Refresh) => self.panel_action(Hit::Browse(Nav::Refresh)),
            Some(Aftermath::Review) => self.panel_action(Hit::Browse(Nav::Begin(Intent::Review))),
            Some(Aftermath::Say(why)) => self.workspace.say(why),
            None => {}
        }
        self.enter_window(back);
    }

    pub(in crate::ui) fn catalogue_key(&mut self, press: &KeyPress) -> bool {
        if !self.workspace.win().panel.browser.open {
            return false;
        }
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        if bound.is_some_and(|command| command != crate::model::commands::Command::Paste) {
            return false;
        }
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return true;
        }
        self.app_keys.insert(press.code);
        if !self.panel_paste_key(press) {
            self.extension_key(press);
            self.redraw();
        }
        true
    }

    fn extension_key(&mut self, press: &KeyPress) {
        let panel = &self.workspace.win().panel;
        if let Some((index, images)) = panel.browser.enlarged() {
            if let Some(nav) = screenshot_key(press, index, images.len()) {
                self.panel_action(Hit::Browse(nav));
            }
            return;
        }
        let reading = !panel.setting_up() && panel.browser.reading().is_some();
        match press.chord_key() {
            Some("up" | "down" | "space") if reading => self.settings_key(press),
            Some("escape") => self.panel_action(Hit::Browse(Nav::Back)),
            Some("tab" | "up" | "down") => self.move_extension_focus(press),
            Some("enter") if press.action == KeyAction::Press => {
                if panel.focus == Some(Field::Repository) {
                    self.panel_action(Hit::Inspect)
                } else if let Some(hit) = panel.browser.focus.filter(|_| panel.focus != Some(Field::Search)) {
                    self.panel_action(hit)
                } else if panel.focus == Some(Field::Search) && panel.browser.rows().next().is_some() {
                    self.panel_action(Hit::Browse(Nav::Details(0)));
                }
            }
            Some("pageup" | "pagedown" | "home" | "end") => self.settings_key(press),
            _ if matches!(panel.focus, Some(Field::Search | Field::Repository)) => self.edit_panel(press),
            _ => {}
        }
    }
    fn move_extension_focus(&mut self, press: &KeyPress) {
        let controls = &self.ui().scene.extension_controls;
        if controls.is_empty() {
            return;
        }
        let focus = self.workspace.win().panel.browser.focus;
        let index = controls.iter().position(|(hit, _)| Some(*hit) == focus);
        let backward = press.chord_key() == Some("up") || press.mods.shift.is_some();
        let next = if backward {
            (index.unwrap_or(0) + controls.len() - 1) % controls.len()
        } else {
            index.map_or(0, |n| (n + 1) % controls.len())
        };
        let (hit, scroll) = controls[next];
        self.workspace.settings_scroll = scroll;
        let p = &mut self.workspace.win_mut().panel;
        p.select(Some(if let Hit::Edit(field) = hit { field } else { Field::Surface }));
        p.browser.focus = Some(hit);
    }
}

/// A screenshot goes over the page, and a choice is made where it is.
fn stays_in_place(hit: Hit) -> bool {
    matches!(hit, Hit::Background | Hit::Edit(_) | Hit::Scope(_) | Hit::Notes(_) | Hit::Browse(Nav::Image(_)))
}

/// What a key does over screenshot `index` of `count`: the next, the one
/// before, or back to the page.
fn screenshot_key(press: &KeyPress, index: usize, count: usize) -> Option<Nav> {
    match press.chord_key()? {
        "tab" if press.mods.shift.is_some() => Some(Nav::Image(Some((index + count - 1) % count))),
        "left" | "up" => Some(Nav::Image(Some((index + count - 1) % count))),
        "tab" | "right" | "down" => Some(Nav::Image(Some((index + 1) % count))),
        "escape" | "enter" | "space" if press.action == KeyAction::Press => Some(Nav::Image(None)),
        _ => None,
    }
}
