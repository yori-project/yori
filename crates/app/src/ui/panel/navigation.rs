use super::*;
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
                let shown = pane.is_some_and(|p| w.layout.active_in(id).is_some_and(|t| t.focus == p));
                (shown != window.panel.browser.open).then_some((id, shown))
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
        panel.browser.was_visible = panel.visible;
        panel.browser.open = true;
        panel.visible = true;
        self.panel_action(Hit::Browse(Nav::Refresh));
    }

    /// Review and removal belong to the private side panel. Cancelling
    /// removal returns to the release the person was inspecting.
    pub(super) fn follow_catalogue_action(&mut self, was_open: bool, hit: Hit) {
        let opened = self.workspace.win().panel.browser.open;
        if opened == was_open {
            // A screenshot goes over the page, which stays where it was.
            if opened && matches!(hit, Hit::Browse(nav) if !matches!(nav, Nav::Image(_))) {
                self.workspace.settings_scroll = 0.;
            }
            return;
        }
        if opened {
            let _ = self.run_command(crate::model::commands::Command::Extensions, &[]);
        } else if let Err(why) = self.workspace.close_settings_page() {
            self.workspace.say(why);
        }
        self.measure();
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
        let reading = panel.browser.reading().is_some();
        match press.chord_key() {
            Some("up" | "down" | "space") if reading => self.settings_key(press),
            Some("escape") => self.panel_action(Hit::Browse(Nav::Back)),
            Some("tab" | "up" | "down") => self.move_extension_focus(press),
            Some("enter") if press.action == KeyAction::Press => {
                if let Some(hit) = panel.browser.focus.filter(|_| panel.focus != Some(Field::Search)) {
                    self.panel_action(hit)
                } else if panel.focus == Some(Field::Search) && panel.browser.rows().next().is_some() {
                    self.panel_action(Hit::Browse(Nav::Details(0)));
                }
            }
            Some("pageup" | "pagedown" | "home" | "end") => self.settings_key(press),
            _ if panel.focus == Some(Field::Search) => self.edit_panel(press),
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
        p.select(Some(if hit == Hit::Edit(Field::Search) { Field::Search } else { Field::Surface }));
        p.browser.focus = Some(hit);
    }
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
