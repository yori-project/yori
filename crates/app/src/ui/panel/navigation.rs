use super::*;
impl App {
    pub(in crate::ui) fn open_extensions(&mut self) {
        self.cancel_panel_composition();
        self.forget_panel_input();
        if self.workspace.win().panel.removing {
            self.panel_action(Hit::Cancel);
        }
        let panel = &mut self.workspace.win_mut().panel;
        if !panel.browser.open {
            panel.browser.was_visible = panel.visible;
        }
        panel.visible = true;
        self.panel_action(Hit::Browse(Nav::Refresh));
    }
    pub(super) fn extension_key(&mut self, press: &KeyPress) {
        let panel = &self.workspace.win().panel;
        match press.chord_key() {
            Some("escape") => self.panel_action(Hit::Browse(Nav::Back)),
            Some("tab" | "up" | "down") => self.move_extension_focus(press),
            Some("enter") if press.action == KeyAction::Press => {
                if let Some(hit) = panel.browser.focus.filter(|_| panel.focus != Some(Field::Search)) {
                    self.panel_action(hit)
                } else if panel.focus == Some(Field::Search) && panel.browser.rows().next().is_some() {
                    self.panel_action(Hit::Browse(Nav::Details(0)));
                }
            }
            _ if panel.focus == Some(Field::Search) => self.edit_panel(press),
            _ => {}
        }
    }
    fn move_extension_focus(&mut self, press: &KeyPress) {
        let controls: Vec<_> = self
            .ui()
            .scene
            .hits
            .iter()
            .filter_map(|area| match area.target {
                Target::Panel(_, hit @ (Hit::Browse(_) | Hit::Edit(Field::Search))) => Some(hit),
                _ => None,
            })
            .collect();
        if controls.is_empty() {
            return;
        }
        let p = &mut self.workspace.win_mut().panel;
        let index = controls.iter().position(|hit| Some(*hit) == p.browser.focus);
        let backward = press.chord_key() == Some("up") || press.mods.shift.is_some();
        let next = if backward {
            (index.unwrap_or(0) + controls.len() - 1) % controls.len()
        } else {
            index.map_or(0, |n| (n + 1) % controls.len())
        };
        let hit = controls[next];
        p.select(Some(if hit == Hit::Edit(Field::Search) { Field::Search } else { Field::Surface }));
        p.browser.focus = Some(hit);
    }
}
