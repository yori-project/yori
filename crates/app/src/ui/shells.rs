//! Drawing the helper shells side panel beside the panes and handling its
//! clicks: mirrors `ui::chat` for layout, width, and Float look styling.

pub(super) mod button;
mod panel;

use super::App;
use super::scene::{Look, Scene, Target};
use super::text::Fonts;
use crate::model::layout::Rect;
use crate::model::shells::PanelPlace;
use crate::model::theme::Theme;
use crate::model::workspace::Workspace;

/// An open shells side panel's width, matching the chat side panel.
pub const OPEN: f32 = super::chat::OPEN;
/// Minimum width the panes keep beside the shells panel.
pub const PANES_KEEP: f32 = super::chat::PANES_KEEP;

/// Reserves room for the shells side panel beside the panes when shown.
pub fn place(w: &Workspace, theme: &Theme, area: Rect) -> (Rect, Option<PanelPlace>) {
    if w.shells_shown().is_none() {
        return (area, None);
    }
    let gap = theme.pane.gap;
    if area.w - OPEN - gap < PANES_KEEP {
        return (area, Some(PanelPlace::NoRoom));
    }
    let panes = Rect::new(area.x, area.y, area.w - OPEN - gap, area.h);
    let side = Rect::new(panes.right() + gap, area.y, OPEN, area.h);
    (panes, Some(PanelPlace::Beside(side)))
}

/// Draws the shells side panel where geometry placed it.
pub fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(PanelPlace::Beside(rect)) = w.win().geometry.and_then(|g| g.shells) else { return };
    let Some(shown) = w.shells_shown() else { return };
    let mut canvas = super::canvas::Canvas { s, look, fonts };
    let ui = canvas.ui();
    canvas.s.rect(rect, ui.pane, look.theme.pane.radius);
    let most = panel::draw(&mut canvas, w, &shown, rect);
    canvas.s.shells_most = Some(most);
}

impl App {
    /// Handles a click on a pane bar's shells button or inside the shells side
    /// panel. Returns true when handled.
    pub(super) fn shells_clicked(&mut self, target: &Target) -> bool {
        let done = match target {
            Target::Shells(crate::model::shells::Hit::Button(pane)) => {
                self.workspace.shells_button_click(*pane);
                Ok(())
            }
            Target::Shells(hit) => self.workspace.shells_click(*hit),
            _ => return false,
        };
        if let Err(why) = done {
            self.workspace.say(why);
        }
        true
    }

    /// Scrolls the helper shells side panel when the pointer is over its body.
    pub(super) fn scrolled_shells_at(&mut self, (x, y): (f32, f32), rows: isize) -> bool {
        let over = self
            .ui()
            .scene
            .hits
            .iter()
            .any(|h| h.target == Target::Shells(crate::model::shells::Hit::Body) && h.rect.contains(x, y));
        if !over {
            return false;
        }
        let most = self.ui().scene.shells_most.map_or(0.0, |(most, _)| most);
        let is_log =
            self.workspace.shells_shown().is_some_and(|p| matches!(p.view, crate::model::shells::View::Log(_)));
        let delta = if is_log { -(rows as f32) * self.cell.1 } else { rows as f32 * self.cell.1 };
        self.workspace.shells_scroll(delta, most);
        self.redraw();
        true
    }
}
