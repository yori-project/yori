//! Dragging a tab out of the strip: once the
//! pointer is more than 40 px above or below the strip, or outside the
//! window, the tab is out. The strip closes up where it was and the tab
//! follows the pointer inside the window; beyond its edge there is only
//! the pointer. Over another of the app's windows (macOS and X11, where a
//! window knows where it is on the screen), that window draws the gap where
//! the tab would land. Let go there, the tab moves into that window; let go
//! anywhere else, it opens in a new window, placed so the tab lies under
//! the pointer. A window's only tab let go outside every window goes back:
//! a new window would be the same window. On Wayland a window can't learn
//! where it or the others are: a tab let go outside its window opens a new
//! one wherever the compositor puts it, and moving into another window is
//! `tab.to-window`.

use super::*;
use crate::language::Said;
use crate::model::layout::{Rect, WindowId as Win};
use crate::model::strip;

/// How far above or below the strip the pointer goes before a tab is out.
pub const OUT: f32 = 40.0;

/// A tab being dragged, out of the strip or not.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct DragOut {
    /// It is out.
    pub out: bool,
    /// The other window of the app it is over, if any.
    pub over: Option<Win>,
}

/// A window's inner area on the screen, in logical pixels: `None` where
/// the platform doesn't say (Wayland).
pub(super) fn screen_rect(window: &Window) -> Option<Rect> {
    let p = window.inner_position().ok()?;
    let k = window.scale_factor();
    let size = window.inner_size().to_logical::<f64>(k);
    Some(Rect::new((p.x as f64 / k) as f32, (p.y as f64 / k) as f32, size.width as f32, size.height as f32))
}

impl App {
    /// Whether `(x, y)`, in the current window, is out of its strip.
    pub(super) fn is_out(&self, x: f32, y: f32) -> bool {
        let (w, h) = self.workspace.win().window;
        let inside = x >= 0.0 && y >= 0.0 && x < w && y < h;
        let Some(row) = self.ui().scene.strip_row else { return !inside };
        !inside || y < row.y - OUT || y > row.bottom() + OUT
    }

    /// The point `(x, y)` of the current window, on the screen.
    fn on_screen(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let r = screen_rect(&self.ui().surface.as_ref()?.window)?;
        Some((r.x + x, r.y + y))
    }

    /// The other window of the app at screen point `at`, the one focused
    /// latest where they overlap, and where in it `at` is.
    fn window_at(&self, at: (f32, f32)) -> Option<(Win, (f32, f32))> {
        self.workspace.layout.recent().iter().copied().filter(|w| *w != self.ui_current).find_map(|w| {
            let r = screen_rect(&self.wins.get(&w)?.surface.as_ref()?.window)?;
            r.contains(at.0, at.1).then_some((w, (at.0 - r.x, at.1 - r.y)))
        })
    }

    /// The tab dragged moved to `(x, y)`: out or not, and over which other
    /// window, which draws where it would land in its strip.
    pub(super) fn tab_dragged(&mut self, tab: TabId, x: f32, y: f32) {
        let out = self.is_out(x, y);
        let (w, h) = self.workspace.win().window;
        let outside = x < 0.0 || y < 0.0 || x >= w || y >= h;
        let over = if outside { self.on_screen(x, y).and_then(|at| self.window_at(at)) } else { None };
        let before = self.ui().drag_out.and_then(|d| d.over);
        if before != over.map(|(w, _)| w) {
            self.mark_foreign(before, None);
        }
        if let Some((w, local)) = over {
            self.mark_foreign(Some(w), Some((tab, local.0, local.1)));
        }
        self.ui_mut().drag_out = Some(DragOut { out, over: over.map(|(w, _)| w) });
    }

    /// Window `window` draws `foreign` over its strip (or nothing).
    fn mark_foreign(&mut self, window: Option<Win>, foreign: Option<(TabId, f32, f32)>) {
        let Some(window) = window else { return };
        if let Some(ui) = self.wins.get_mut(&window) {
            ui.foreign = foreign;
            if let Some(s) = &ui.surface {
                s.window.request_redraw();
                ui.frame_asked = true;
                self.asks += 1;
            }
        }
    }

    /// The drag is over: no window draws a gap for it any more.
    pub(super) fn end_drag_out(&mut self) -> Option<DragOut> {
        let d = self.ui_mut().drag_out.take();
        self.mark_foreign(d.and_then(|d| d.over), None);
        d
    }

    /// The tab dragged was let go: out of the strip, it moves into the
    /// window it is over, at the gap that window drew, or opens in a
    /// new window under the pointer; `None` when it wasn't out, to be
    /// placed in the strip as a reorder.
    pub(super) fn tab_let_go(&mut self, tab: TabId, grab: f32) -> Option<Result<(), Said>> {
        let d = self.end_drag_out()?;
        if !d.out {
            return None;
        }
        if let Some(w) = d.over {
            // Where its strip drew the gap, if over its strip.
            let before = self.wins.get(&w).and_then(|ui| match ui.scene.strip_drop {
                Some(scene::StripDrop::At(before)) => before,
                _ => None,
            });
            let moved = self.workspace.move_tab_to(tab, w);
            return Some(moved.and_then(|()| match before {
                Some(b) => self.workspace.place_tab(tab, Some(b)),
                None => Ok(()),
            }));
        }
        // A window's only tab goes back: a new window would be this one.
        if self.workspace.layout.window_tabs().len() < 2 {
            return Some(Ok(()));
        }
        let place = self.new_window_place(tab, grab);
        Some(self.workspace.tab_to_new_window_at(Some(tab), place).map(drop))
    }

    /// Where a window opened for tab `tab` let go at the pointer goes, so
    /// the tab lies under the pointer where it was let go: its
    /// top-left corner, in the screen's physical pixels. `None` where the
    /// platform doesn't say where windows are (Wayland).
    fn new_window_place(&self, tab: TabId, grab: f32) -> Option<(i32, i32)> {
        let window = &self.ui().surface.as_ref()?.window;
        let k = window.scale_factor() as f32;
        let at = window.inner_position().ok()?;
        let (px, py) = self.ui().pointer;
        let row = self.ui().scene.strip_row?;
        // The new window has this one's sidebar, so its strip starts where
        // this one's does; the tab follows its group's label there.
        let group = self.workspace.groups().into_iter().find(|g| g.tabs.contains(&tab));
        let label = group
            .and_then(|g| self.ui().scene.labels.iter().find(|(first, ..)| *first == g.tabs[0]))
            .map(|(_, r, _)| r.w + strip::GAP)
            .unwrap_or(0.0);
        let tab_x = row.x + label + grab;
        let tab_y = row.y + row.h / 2.0;
        Some((at.x + ((px - tab_x) * k) as i32, at.y + ((py - tab_y) * k) as i32))
    }
}
