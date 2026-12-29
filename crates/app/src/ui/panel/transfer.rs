//! Only an explicit, confirmed gesture on a live terminal may share content.
use super::*;
use crate::{
    model::{
        layout::Rect,
        pane::{Pane, SeenPane, Status},
    },
    panel::{Transfer, protocol::valid_value},
};

impl App {
    pub(in crate::ui) fn panel_blur(&mut self) {
        self.cancel_panel_composition();
        self.forget_panel_input();
    }
    pub(in crate::ui) fn forget_panel_input(&mut self) {
        let panel = &mut self.workspace.win_mut().panel;
        panel.drag = None;
        panel.cancel_paste();
        if panel.transfer.take().is_some() {
            panel.generation += 1;
            self.redraw();
        }
    }
    pub(super) fn offer(&mut self, scope: Scope) {
        self.workspace.win_mut().panel.generation += 1;
        let transfer = self.capture(scope);
        let panel = &mut self.workspace.win_mut().panel;
        panel.source_missing = transfer.is_none();
        panel.transfer = transfer;
    }
    fn capture(&self, scope: Scope) -> Option<Transfer> {
        if !self.can_share(scope) {
            return None;
        }
        let (pane, area) = self.live_source()?;
        let action = match scope {
            Scope::Storage => return None,
            Scope::Project => project(&pane)?,
            Scope::Selection => Action::Selection { text: self.selected_cells(&pane, area)? },
        };
        let source = format!("{} · {} · {}", pane.id, pane.machine, pane.terminal.as_ref()?);
        Some(Transfer { source, generation: self.workspace.win().panel.generation, action })
    }
    fn can_share(&self, scope: Scope) -> bool {
        let w = &self.workspace;
        let panel = &w.win().panel;
        panel.access
            && panel.allowed(scope)
            && panel.visible
            && w.shown_viewer().is_none()
            && w.win().window_focused
            && w.win().window_shown
            && !self.overlay_open()
    }
    fn live_source(&self) -> Option<(SeenPane<'_>, Rect)> {
        let w = &self.workspace;
        let pane = w.seen_pane(w.keyboard_pane()?)?;
        let (rect, g) = w.pane_at(pane.id, None)?;
        let area = g.terminal_rect(rect);
        if pane.status != Status::Live || self.over_panel(area.x, area.y) {
            return None;
        }
        Some((pane, area))
    }
    pub(in crate::ui) fn check_panel_source(&mut self) {
        let Some(staged) = &self.workspace.win().panel.transfer else { return };
        if self.capture(staged.scope()).as_ref() != Some(staged) {
            self.forget_panel_input();
            self.redraw();
        }
    }
    pub(super) fn confirm_transfer(&mut self) {
        self.check_panel_source();
        let Some(transfer) = self.workspace.win_mut().panel.transfer.take() else { return };
        self.workspace.win_mut().panel.submit(transfer.action);
    }
}
fn project(pane: &Pane) -> Option<Action> {
    let name = std::path::Path::new(pane.folder.as_ref()?).file_name()?.to_str()?;
    (valid_value(name, false) && !name.trim().is_empty()).then(|| Action::Project { name: name.into() })
}

impl Transfer {
    fn scope(&self) -> Scope {
        match self.action {
            Action::Project { .. } => Scope::Project,
            _ => Scope::Selection,
        }
    }
}

impl App {
    fn selected_cells(&self, pane: &SeenPane, area: Rect) -> Option<String> {
        if pane.find.field.is_some() || pane.announcement().is_some() || !pane.askers().is_empty() {
            return None;
        }
        self.read_selection(pane, area)
    }
    fn read_selection(&self, pane: &SeenPane, area: Rect) -> Option<String> {
        if !pane.screen.viewport_at_bottom() || pane.frame.held {
            return None;
        }
        let mut lines = vec![];
        for (r, row) in pane.frame.rows.iter().enumerate() {
            let Some((start, end)) = row.selection else { continue };
            self.visible_range(pane, area, r, start..=end)?;
            let cells = row.cells.get(usize::from(start)..=usize::from(end))?;
            let line: String = cells.iter().map(|cell| row.cell_text(cell)).collect();
            lines.push(line.trim_end().to_owned());
        }
        let text = lines.join("\n");
        if text.is_empty() || !valid_value(&text, true) {
            return None;
        }
        // Reject any selection extending beyond the rendered terminal.
        (pane.screen.selection_text().as_ref() == Some(&text)).then_some(text)
    }

    fn visible_range(
        &self,
        pane: &SeenPane,
        area: Rect,
        row: usize,
        columns: std::ops::RangeInclusive<u16>,
    ) -> Option<()> {
        let (start, end) = columns.into_inner();
        let (left, top) = pane.crop();
        let column = end.checked_sub(left)?;
        let row = row.checked_sub(usize::from(top))?;
        if start < left || end < start || column >= pane.cells.cols || row >= usize::from(pane.cells.rows) {
            return None;
        }
        let (_, g) = self.workspace.pane_at(pane.id, None)?;
        let (width, height) = (g.cell_w, g.cell_h);
        let x = area.x + f32::from(column + 1) * width;
        let y = area.y + (row + 1) as f32 * height;
        (x <= area.right() && y <= area.bottom() && !self.over_panel(x - 0.1, y - 0.1)).then_some(())
    }
}
