//! The pointer over a pane's terminal: the cell under it, mouse reports to
//! a program that asked for them, a selection starting from a click, and
//! focus reports. Its own module as the pointer's way to programs.

use super::App;
use super::drag::Drag;
use crate::model::layout::PaneId;
use crate::model::workspace::PaneClicked;
use std::time::{Duration, Instant};
use yori_vt::{MouseAction, MouseEvent, MouseGeometry};

/// A pane, a cell in its view `(col, row)`, and where in the cell (fractions).
type CellHit = (PaneId, (u16, u16), (f32, f32));

/// Two clicks this close together are a double-click: `double_click` in
/// the timer table (400 ms).
pub(super) fn double_click() -> Duration {
    yori_proto::timers::get().double_click
}

impl App {
    /// The pane under `(x, y)` and the cell there, in its view (what its
    /// selection and the program's mouse reports count in), with where in
    /// the cell, as fractions.
    pub(super) fn cell_at(&self, x: f32, y: f32) -> Option<CellHit> {
        if self.over_panel(x, y) {
            return None;
        }
        let (pane, _) = self.workspace.pane_rects().into_iter().find(|(_, r)| r.contains(x, y))?;
        self.cell_in(pane, x, y)
    }

    /// The cell of `pane` at `(x, y)`, held to the pane's edge when the
    /// point is outside it (a drag that leaves the pane, or its release),
    /// with where in the cell, as fractions.
    pub(super) fn cell_in(&self, pane: PaneId, x: f32, y: f32) -> Option<CellHit> {
        let rects = self.workspace.pane_rects();
        let mut copies = rects.iter().filter(|(id, _)| *id == pane);
        let (_, rect) = *copies.clone().find(|(_, rect)| rect.contains(x, y)).or_else(|| copies.next())?;
        let g = self.workspace.geometry_for_pane(pane, rect)?;
        let p = self.workspace.panes.get(&pane)?.seen_in(pane, g.cells(rect));
        let t = g.terminal_rect(rect);
        let (cw, ch) = self.cell;
        let (cols_shown, rows_shown) = (f32::from(p.cells.cols.max(1)), f32::from(p.cells.rows.max(1)));
        // Just inside the last cell, so a point past the edge is on it.
        let fx = ((x - t.x) / cw).clamp(0.0, cols_shown - 0.001);
        let fy = ((y - t.y) / ch).clamp(0.0, rows_shown - 0.001);
        let (left, top) = p.crop();
        let (cols, rows) = p.screen.size();
        let col = (fx.floor() as u16).saturating_add(left);
        let row = (fy.floor() as u16).saturating_add(top);
        Some((pane, (col.min(cols.saturating_sub(1)), row.min(rows.saturating_sub(1))), (fx.fract(), fy.fract())))
    }

    /// Whether `pane`'s program has the mouse: it asked for reports, and
    /// this pane drives (Shift+drag still selects).
    pub(super) fn reports_mouse(&self, pane: PaneId, shift: bool) -> bool {
        !shift
            && self
                .workspace
                .panes
                .get(&pane)
                .is_some_and(|p| p.is_driving() && p.status.takes_keys() && p.screen.mouse_tracking())
    }

    /// Report a mouse event over `pane` at `(x, y)` to its program, in
    /// the tracking mode and format it asked for.
    pub(super) fn report_mouse(
        &mut self,
        pane: PaneId,
        x: f32,
        y: f32,
        action: MouseAction,
        button: Option<yori_vt::MouseButton>,
    ) {
        let Some((_, cell, frac)) = self.cell_in(pane, x, y) else { return };
        let Some(p) = self.workspace.panes.get(&pane) else { return };
        // Whole cells in device pixels, so every report names exactly the
        // cell the pointer is on whatever the cell's fractional size.
        let k = self.ui().scale as f32;
        let (cw, ch) = (((self.cell.0 * k).round() as u32).max(1), ((self.cell.1 * k).round() as u32).max(1));
        let (cols, rows) = p.screen.size();
        // One encoder for every pane: what it remembers of the last cell
        // reported (motion in a cell it already named isn't sent again)
        // belongs to the pane it was.
        if let Some(ui) = self.wins.get_mut(&self.ui_current)
            && ui.mouse_pane != Some(pane)
        {
            self.mouse_encoder.reset();
            ui.mouse_pane = Some(pane);
        }
        self.mouse_encoder.set_modes_from(&p.screen);
        self.mouse_encoder.set_geometry(MouseGeometry {
            width: u32::from(cols) * cw,
            height: u32::from(rows) * ch,
            cell_width: cw,
            cell_height: ch,
            ..MouseGeometry::default()
        });
        self.mouse_encoder.set_any_button_pressed(matches!(self.ui().drag, Some(Drag::Report(..))));
        let event = MouseEvent {
            action,
            button,
            mods: self.modifiers.mods(),
            x: (f32::from(cell.0) + frac.0) * cw as f32,
            y: (f32::from(cell.1) + frac.1) * ch as f32,
        };
        let bytes = self.mouse_encoder.encode(&event).unwrap_or_default();
        self.workspace.report_to(pane, bytes);
    }

    /// A button went down over `pane`: the program's, if it has the
    /// mouse; else a selection, by word on a double click and by line on a
    /// triple.
    pub(super) fn pane_pointer_down(&mut self, pane: PaneId, button: yori_vt::MouseButton, shift: bool) {
        let (x, y) = self.ui().pointer;
        if button == yori_vt::MouseButton::Left
            && self.workspace.viewers.get(&pane).is_some_and(|v| v.shows_image_canvas())
        {
            self.ui_mut().drag = Some(Drag::ImagePan { pane, last: (x, y) });
            return;
        }
        // In a viewer: place caret / multi-cursor (editable) or start selection (read-only).
        if button == yori_vt::MouseButton::Left
            && !self.workspace.viewers.get(&pane).is_some_and(|v| v.in_preview())
            && let Some(at) = self.viewer_position(pane, x, y)
        {
            self.viewer_pointer_down(pane, at, shift);
            return;
        }
        // A right click opens the pane menu, whatever the program asked of
        // the mouse (the click is the app's, never
        // the program's); the selection stays as it is.
        if button == yori_vt::MouseButton::Right {
            let link = self.link_target_at_pointer(pane);
            let file_path = self.file_path_at_pointer(pane);
            self.workspace.open_pane_menu_on(pane, (x, y), PaneClicked { link, file_path });
            self.redraw();
            return;
        }
        if self.link_pressed(pane, button) {
            return;
        }
        if self.reports_mouse(pane, shift) {
            self.report_mouse(pane, x, y, MouseAction::Press, Some(button));
            self.ui_mut().drag = Some(Drag::Report(pane, button));
            return;
        }
        if button == yori_vt::MouseButton::Left {
            self.select_from_click(pane, x, y);
        }
    }

    /// Left-click in a viewer: single/double/triple click with Shift/Alt for
    /// editable files, or plain drag-select for read-only ones.
    fn viewer_pointer_down(&mut self, pane: PaneId, at: (usize, usize), shift: bool) {
        let count = self.viewer_click_count(pane, at);
        let alt = self.modifiers.held.alt;
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return };
        if !v.is_editable() {
            v.selection = None;
            self.ui_mut().drag = Some(Drag::ViewerSelect(pane, at));
            self.redraw();
            return;
        }
        match count {
            1 => {
                v.edit(|e| e.click(at.0, at.1, shift, alt));
                self.ui_mut().drag = Some(Drag::ViewerSelect(pane, at));
            }
            2 => {
                v.edit(|e| e.double_click(at.0, at.1, alt));
            }
            _ => {
                v.edit(|e| e.triple_click(at.0, alt));
            }
        }
        self.redraw();
    }

    fn viewer_click_count(&mut self, pane: PaneId, at: (usize, usize)) -> u8 {
        let now = Instant::now();
        let cell = (at.1.min(u16::MAX as usize) as u16, at.0.min(u16::MAX as usize) as u16);
        let count = match self.ui().clicks {
            Some((when, p, c, n)) if p == pane && c == cell && now.duration_since(when) < double_click() => n % 3 + 1,
            _ => 1,
        };
        self.ui_mut().clicks = Some((now, pane, cell, count));
        count
    }

    /// A left click in `pane` at `(x, y)`: a selection starts there, by
    /// word on a double click and by line on a triple.
    fn select_from_click(&mut self, pane: PaneId, x: f32, y: f32) {
        let Some((_, cell, _)) = self.cell_at(x, y).filter(|(p, ..)| *p == pane) else { return };
        let now = Instant::now();
        let count = match self.ui().clicks {
            Some((at, p, c, n)) if p == pane && c == cell && now.duration_since(at) < double_click() => n % 3 + 1,
            _ => 1,
        };
        self.ui_mut().clicks = Some((now, pane, cell, count));
        let Some(p) = self.workspace.panes.get_mut(&pane) else { return };
        match count {
            1 => {
                p.screen.clear_selection();
                self.ui_mut().drag = Some(Drag::Select(pane, cell, false));
            }
            2 => {
                let _ = p.screen.select_word(cell);
            }
            _ => {
                let _ = p.screen.select_line(cell);
            }
        }
        self.redraw();
    }

    /// Tell the pane that has the keyboard, and the one that just lost
    /// it, when its program asked (mode 1004), while it drives.
    pub(super) fn report_focus(&mut self) {
        let now = if self.ui().focused { self.workspace.keyboard_pane() } else { None };
        if now == self.focus_reported {
            return;
        }
        for (pane, gained) in [(self.focus_reported, false), (now, true)] {
            let Some(pane) = pane else { continue };
            if let Some(bytes) = self.workspace.panes.get(&pane).and_then(|p| p.screen.focus_report(gained)) {
                self.workspace.report_to(pane, bytes);
            }
        }
        self.focus_reported = now;
    }
}
