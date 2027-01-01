//! A tab, a group or a pane dragged over the tab strip: what it moves
//! onto, the strip scrolling at its ends, where a lifted pane would land,
//! and cancelling. Its own module as the drag in the strip.

use super::drag::Drag;
use super::scene::Target;
use super::{App, scene};
use crate::model::commands::Command;
use crate::model::layout::PaneId;
use std::time::Instant;

impl App {
    /// Whether the pointer is over the tab strip, with nothing over it.
    pub(super) fn over_strip(&self) -> bool {
        let (x, y) = self.ui().pointer;
        !self.overlay_open() && self.ui().scene.strip.is_some_and(|s| s.contains(x, y))
    }

    /// Move the tab or the group being dragged onto what the pointer is
    /// over, as last drawn. A pointer at or past an end of the strip counts
    /// as on that end's last pixel: what is drawn there is what it has
    /// reached, and a tab there on its own group's label goes first.
    pub(super) fn strip_drag_to_pointer(&mut self) {
        let (x, y) = self.ui().pointer;
        let Some(view) = self.ui().scene.strip else { return };
        let at_end = crate::model::strip::edge(x, view.x, view.right()) != 0.0;
        let x = x.clamp(view.x, (view.right() - 0.5).max(view.x));
        // The strip's own tabs and labels only: at its left end the
        // sidebar's edge lies over its first pixels.
        let in_strip = |t: &Target| matches!(t, Target::Tab(..) | Target::GroupLabel(_));
        let over = self
            .ui()
            .scene
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y) && in_strip(&h.target))
            .map(|h| h.target.clone());
        // A tab lifted lands where it's let go: only a group moves as it passes
        // over another.
        let _ = at_end;
        match (&self.ui().drag, over) {
            (Some(Drag::Group(from)), Some(Target::Tab(to, _) | Target::GroupLabel(to))) if to != *from => {
                self.workspace.move_group(*from, to);
            }
            _ => {}
        }
    }

    /// Which way the strip scrolls now for what's dragged in it (the
    /// model's `strip::edge`): only while a tab or a group is dragged with
    /// the pointer at or past one of its ends, and there is more beyond
    /// that end.
    fn strip_edge(&self) -> f32 {
        if !matches!(self.ui().drag, Some(Drag::Tab { moved: true, .. } | Drag::Group(_))) {
            return 0.0;
        }
        // A tab out of the strip doesn't scroll it.
        if self.ui().drag_out.is_some_and(|d| d.out) {
            return 0.0;
        }
        let Some(view) = self.ui().scene.strip else { return 0.0 };
        let way = crate::model::strip::edge(self.ui().pointer.0, view.x, view.right());
        let (scroll, most) = (self.ui().scene.strip_scroll, self.ui().scene.strip_most);
        if (way < 0.0 && scroll > 0.0) || (way > 0.0 && scroll < most) { way } else { 0.0 }
    }

    /// A tab or a group dragged with the pointer held at or past an end
    /// of the strip: the strip scrolls steadily, a step each display refresh
    /// for as long as it stays there, and what's dragged moves on over what
    /// comes into view. A timer only while that lasts; when the next step
    /// is due.
    pub(super) fn strip_edge_turn(&mut self, now: Instant) -> Option<Instant> {
        let way = self.strip_edge();
        if way == 0.0 {
            self.edge_due = None;
            self.edge_at = None;
            return None;
        }
        if self.edge_due.is_none_or(|due| due <= now) {
            let elapsed = self.edge_at.map_or(self.refresh, |last| now.saturating_duration_since(last));
            self.edge_at = Some(now);
            self.edge_due = Some(now + self.refresh);
            self.workspace.win_mut().strip_scroll += crate::model::strip::edge_scroll(way, elapsed);
            // Drawn there (held within what there is), then what's
            // dragged onto what is now under the pointer.
            self.rebuild();
            self.strip_drag_to_pointer();
            self.redraw();
        }
        self.edge_due
    }

    /// What the strip draws as being dragged.
    pub(super) fn strip_drag(&self) -> Option<scene::StripDrag> {
        match self.ui().drag {
            Some(Drag::Tab { tab, grab, moved: true, .. }) => Some(scene::StripDrag::Tab {
                tab,
                x: self.ui().pointer.0,
                grab,
                out: self.ui().drag_out.is_some_and(|d| d.out).then_some(self.ui().pointer),
                foreign: false,
            }),
            Some(Drag::Group(tab)) => Some(scene::StripDrag::Group(tab)),
            Some(Drag::PaneBar { pane, moved: true, .. }) => Some(scene::StripDrag::Pane {
                pane,
                at: self.ui().pointer,
                onto: self.ui().pane_onto,
                private: self.workspace.goes_private(pane),
            }),
            // Another window's tab over this one's strip.
            _ => self
                .ui()
                .foreign
                .filter(|(_, x, y)| self.ui().scene.strip_row.is_some_and(|r| r.contains(*x, *y)))
                .map(|(tab, x, _)| scene::StripDrag::Tab { tab, x, grab: 0.0, out: None, foreign: true }),
        }
    }

    /// A tab, a pane or a sidebar entry being dragged goes back where it was,
    /// nothing changed, and a picture stays where it was moved to: Escape, or
    /// the window losing the focus.
    pub(super) fn cancel_drag(&mut self) -> bool {
        if matches!(self.ui().drag, Some(Drag::Layout(_))) {
            self.ui_mut().drag = None;
            self.workspace.layouts.copies.editor.cancel_drag();
            self.redraw();
            return true;
        }
        if matches!(self.ui().drag, Some(Drag::Entry { .. } | Drag::ImagePan { .. })) {
            self.ui_mut().drag = None;
            self.ui_mut().entry_drop = None;
            self.redraw();
            return true;
        }
        let lifted = matches!(self.ui().drag, Some(Drag::Tab { moved: true, .. } | Drag::PaneBar { moved: true, .. }));
        if lifted {
            self.ui_mut().drag = None;
            self.ui_mut().pane_onto = None;
            self.end_drag_out();
            self.redraw();
        }
        lifted
    }

    /// Where a lifted pane would land if let go at `(x, y)`: another pane
    /// of its tab, on the side nearest the pointer.
    pub(super) fn pane_drop_at(&self, pane: PaneId, x: f32, y: f32) -> Option<(PaneId, crate::model::workspace::Side)> {
        if self.ui().scene.strip_row.is_some_and(|r| r.contains(x, y)) {
            return None;
        }
        self.workspace
            .pane_rects()
            .into_iter()
            .find(|(id, r)| *id != pane && r.contains(x, y))
            .map(|(id, r)| (id, crate::model::layout::drop_side(r, x, y)))
    }

    pub(super) fn close(&mut self, pane: PaneId) {
        self.workspace.focus(pane);
        let _ = self.run_command(Command::ClosePane, &[]);
    }
}
