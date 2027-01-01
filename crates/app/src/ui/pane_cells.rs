//! Pointing uses the copy under the pointer, keyboard actions the focused one.
use super::App;
use crate::model::layout::PaneId;

impl App {
    pub(super) fn personal_cell(&self) -> (f32, f32) {
        self.fonts.personal(self.settings.terminal_font_size).cell
    }

    pub(super) fn keyboard_cell(&self) -> (f32, f32) {
        self.workspace.keyboard_pane().map_or_else(|| self.personal_cell(), |id| self.pane_cell(id))
    }

    pub(super) fn pane_set(&self, pane: PaneId) -> Option<super::text::Set> {
        let dressed = self.ui().dressing.shown.as_ref()?;
        let (_, node) = self.workspace.copy_at(pane, None)?;
        dressed.set(&node)
    }

    pub(super) fn pane_cell(&self, pane: PaneId) -> (f32, f32) {
        self.workspace.pane_at(pane, None).map_or_else(|| self.personal_cell(), |(_, g)| (g.cell_w, g.cell_h))
    }

    pub(super) fn cell_there(&self, x: f32, y: f32) -> (f32, f32) {
        let Some(d) = self.ui().dressing.shown.as_ref().filter(|d| d.active.is_some()) else {
            return self.personal_cell();
        };
        self.ui()
            .scene
            .places
            .drawn
            .iter()
            .rev()
            .find_map(|place| {
                let spot = place.open()?;
                if !spot.slot.contains(x, y) {
                    return None;
                }
                d.set(&place.id).map(|s| s.cell)
            })
            .unwrap_or_else(|| self.personal_cell())
    }
}
