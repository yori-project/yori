//! The pointer moving: what it is over, what is being dragged following
//! it, and a program that has the mouse told. Its own module as the
//! pointer's motion.

use super::drag::Drag;
use super::scene::Target;
use super::{App, sidebar};
use crate::model::layout::Axis;
use crate::model::workspace::ShownSidebar;
use yori_vt::MouseAction;

impl App {
    pub(super) fn pointer_move(&mut self, x: f32, y: f32) {
        self.ui_mut().pointer = (x, y);
        match &self.ui().drag {
            Some(Drag::Divider(path, axis)) => {
                let at = if *axis == Axis::Right { x } else { y };
                let path = path.clone();
                self.workspace.drag_divider(&path, at);
                self.redraw();
            }
            Some(Drag::Sidebar) => {
                // Below 160 px it snaps to the rail; dragged out of the
                // rail, the full sidebar comes back. The
                // width dragged to is the person's, which a narrow window
                // shows narrower.
                let shown = self.workspace.sidebar_shown();
                if x < sidebar::SNAP_TO_RAIL {
                    if shown != ShownSidebar::Rail {
                        self.workspace.close_sidebar();
                    }
                } else {
                    if shown == ShownSidebar::Rail {
                        self.workspace.open_sidebar();
                    }
                    self.workspace.set_sidebar_width(x);
                }
                self.redraw();
            }
            Some(Drag::Machine(id, from, moved)) => {
                if !*moved && (x - from.0).hypot(y - from.1) > 4.0 {
                    let id = id.clone();
                    self.ui_mut().drag = Some(Drag::Machine(id, *from, true));
                }
            }
            Some(Drag::Pin(..) | Drag::PinGroup(..)) => self.pin_dragged(x, y),
            Some(Drag::ViewerSelect(pane, from)) => {
                let (pane, from) = (*pane, *from);
                self.drag_viewer_select(pane, from, (x, y));
            }
            Some(Drag::SnippetSelect(field)) => self.drag_snippet_select(*field, x, y),
            Some(Drag::QuickActionRow { surface, placed, from, moved }) => {
                if !*moved && (x - from.0).hypot(y - from.1) > 4.0 {
                    let (surface, placed, from) = (*surface, placed.clone(), *from);
                    self.ui_mut().drag = Some(Drag::QuickActionRow { surface, placed, from, moved: true });
                }
                self.redraw();
            }
            Some(Drag::Tab { tab, from, grab, moved }) => {
                let (tab, from, grab) = (*tab, *from, *grab);
                if !*moved && (x - from.0).hypot(y - from.1) <= 4.0 {
                    return;
                }
                // Lifted, it follows the pointer and lands where it's let go. A
                // motion never scrolls the strip: held at or past one of its
                // ends, it scrolls by time (`strip_edge_turn`).
                self.ui_mut().drag = Some(Drag::Tab { tab, from, grab, moved: true });
                // Out of the strip, or over another window.
                self.tab_dragged(tab, x, y);
                self.redraw();
            }
            Some(Drag::PaneBar { pane, from, moved }) => {
                let (pane, from) = (*pane, *from);
                if !*moved {
                    if (x - from.0).hypot(y - from.1) <= 4.0 {
                        return;
                    }
                    let tab = self.workspace.layout.tab_of(pane).map(|t| (t.id, t.root.panes().len()));
                    match tab {
                        // A tab of one pane: its bar drags its tab.
                        Some((tab, 1)) => {
                            let grab = self.ui().scene.tabs.iter().find(|(t, ..)| *t == tab).map(|(_, r, _)| r.w / 2.0);
                            self.ui_mut().drag = Some(Drag::Tab { tab, from, grab: grab.unwrap_or(16.0), moved: true });
                            self.redraw();
                            return;
                        }
                        Some(_) => {}
                        None => {
                            self.ui_mut().drag = None;
                            return;
                        }
                    }
                    // A shared session's panes stay in their tabs: it
                    // doesn't lift, its bar saying why; but for an Owner of
                    // the session, taking it private.
                    if let Err(why) = self.workspace.lifts(pane) {
                        self.ui_mut().drag = None;
                        self.workspace.say_on(pane, why);
                        self.redraw();
                        return;
                    }
                    // Zoom ends as it lifts.
                    if self.workspace.win().zoomed == Some(pane) {
                        let _ = self.workspace.toggle_zoom(Some(pane));
                    }
                }
                self.ui_mut().drag = Some(Drag::PaneBar { pane, from, moved: true });
                // A shared session's pane lands nowhere but a strip.
                let private = self.workspace.goes_private(pane);
                self.ui_mut().pane_onto = if private { None } else { self.pane_drop_at(pane, x, y) };
                self.redraw();
            }
            // A group dragged goes onto what the pointer is over. A motion
            // never scrolls the strip: held at or past one of its ends, it
            // scrolls by time (`strip_edge_turn`).
            Some(Drag::Group(_)) => {
                self.strip_drag_to_pointer();
                self.redraw();
            }
            Some(Drag::Select(pane, from, _)) => {
                let (pane, from) = (*pane, *from);
                if let Some((_, cell, _)) = self.cell_in(pane, x, y)
                    && let Some(p) = self.workspace.panes.get_mut(&pane)
                {
                    let _ = p.screen.select(from, cell, false);
                    self.ui_mut().drag = Some(Drag::Select(pane, from, true));
                    self.redraw();
                }
            }
            // A link held opens only where it's let go.
            Some(Drag::Link(..) | Drag::ChatLink(_)) => {}
            // Nothing of the pointer reaches a pane under Jump anywhere or
            // a question (motion, buttons or the wheel).
            Some(Drag::Report(..)) | None if self.overlay_open() => {}
            Some(Drag::Report(pane, button)) => {
                let (pane, button) = (*pane, *button);
                self.report_mouse(pane, x, y, MouseAction::Motion, Some(button));
            }
            None => {
                // A program tracking every motion hears the pointer move.
                if let Some((pane, ..)) = self.cell_at(x, y)
                    && self.reports_mouse(pane, self.modifiers.held.shift)
                {
                    self.report_mouse(pane, x, y, MouseAction::Motion, None);
                }
            }
        }
        self.update_hover(x, y);
        self.mark_link();
    }

    fn update_hover(&mut self, x: f32, y: f32) {
        let hit = self
            .ui()
            .scene
            .hit(x, y)
            .filter(|h| !matches!(h.target, Target::Pane(_) | Target::MoveWindow))
            .filter(|h| !matches!(h.target, Target::PaneBar(p) if !self.workspace.pane_lifts(p)))
            .map(|h| (h.target.clone(), h.rect));
        let hover = hit.as_ref().map(|(t, _)| t.clone());
        let rect = hit.as_ref().map(|(_, r)| *r);
        if hover != self.ui().hover {
            self.set_hover(hover, rect);
            self.redraw();
        }
    }

    fn drag_viewer_select(&mut self, pane: crate::model::layout::PaneId, from: (usize, usize), at: (f32, f32)) {
        let Some(to) = self.viewer_position(pane, at.0, at.1) else { return };
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return };
        if v.is_editable() {
            v.edit(|e| e.drag_to(to.0, to.1));
        } else {
            v.selection = Some(crate::model::viewer::Selection { from, to });
        }
        self.redraw();
    }
}
