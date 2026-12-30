//! A button let go: what a drag lands on, a click finished, a machine's
//! row dropped among the others. Its own module as the pointer's release.

use super::drag::Drag;
use super::scene::Target;
use super::{App, files, scene};
use crate::language::messages::refusals;
use crate::model::commands::Command;
use yori_vt::MouseAction;

impl App {
    pub(super) fn pointer_up(&mut self, button: yori_vt::MouseButton) {
        if self.release_pre_drag(button) {
            return;
        }
        let (x, y) = self.ui().pointer;
        // Where a lifted tab or pane lands is where the last move drew its
        // gap: drawn again now, so a release in the same batch as the move
        // lands where that move put it.
        if matches!(self.ui().drag, Some(Drag::Tab { moved: true, .. } | Drag::PaneBar { moved: true, .. })) {
            self.rebuild();
        }
        match self.ui_mut().drag.take() {
            // A click without a drag selects nothing.
            Some(Drag::Select(pane, _, false)) => {
                if let Some(p) = self.workspace.panes.get_mut(&pane) {
                    p.screen.clear_selection();
                    self.redraw();
                }
            }
            Some(Drag::Report(_, held)) if held == button && self.overlay_open() => {}
            Some(Drag::Report(pane, held)) if held == button => {
                self.report_mouse(pane, x, y, MouseAction::Release, Some(button));
            }
            Some(Drag::Report(pane, held)) => self.ui_mut().drag = Some(Drag::Report(pane, held)),
            Some(Drag::Link(pane, target)) => self.link_released(pane, target, button),
            Some(Drag::ChatLink(target)) => self.chat_link_released(target, button),
            Some(Drag::Tab { tab, grab, moved: true, .. }) => self.tab_dropped(tab, grab),
            // Dropped: no longer drawn lifted.
            Some(Drag::Tab { .. } | Drag::Group(_) | Drag::PaneBar { moved: false, .. }) => self.redraw(),
            Some(Drag::PaneBar { pane, moved: true, .. }) => self.pane_dropped(pane, x, y),
            Some(
                drag @ (Drag::Pin(..)
                | Drag::PinGroup(..)
                | Drag::Machine(..)
                | Drag::QuickAction(_)
                | Drag::Entry { .. }),
            ) => self.release_row_or_pin(drag, x, y),
            _ => {}
        }
    }

    fn release_row_or_pin(&mut self, drag: Drag, x: f32, y: f32) {
        match drag {
            Drag::Machine(id, _, false) => {
                let _ = self.run_command(Command::CollapseMachine, &[id.to_string()]);
            }
            Drag::Machine(id, _, true) => self.machine_dropped(&id, x, y),
            Drag::Pin(machine, pin, _, false) => {
                if let Err(why) = self.workspace.toggle_pin_files(&machine, pin) {
                    self.workspace.say(why);
                }
                self.redraw();
            }
            Drag::Pin(machine, pin, _, true) => self.pin_dropped(&machine, pin, x, y),
            Drag::PinGroup(machine, group, _, false) => {
                self.workspace.toggle_group(&machine, group);
                self.redraw();
            }
            Drag::PinGroup(machine, group, _, true) => self.pin_group_dropped(&machine, group, x, y),
            Drag::QuickAction(held) => self.quick_action_let_go(*held),
            Drag::Entry { at, folder, moved, .. } => self.entry_released(at, folder, moved),
            _ => unreachable!("only row/pin drags reach release_row_or_pin"),
        }
    }

    /// A lifted tab let go where its gap is: out of the strip to another
    /// window, or a new one; over another session's group it goes back,
    /// saying why.
    fn tab_dropped(&mut self, tab: crate::model::layout::TabId, grab: f32) {
        if let Some(result) = self.tab_let_go(tab, grab) {
            if let Err(why) = result {
                self.workspace.say(why);
            }
            self.redraw();
            return;
        }
        let result = match self.ui().scene.strip_drop {
            Some(scene::StripDrop::At(before)) => self.workspace.place_tab(tab, before),
            Some(scene::StripDrop::Away) => Err(refusals::stays_in_group().into()),
            Some(scene::StripDrop::Group(_)) | None => Ok(()),
        };
        if let Err(why) = result {
            self.workspace.say(why);
        }
        self.redraw();
    }

    /// A pane let go at `(x, y)`: on the strip it becomes a tab of its own
    /// there; on another pane of its tab, it goes beside it or swaps;
    /// anywhere else it goes back.
    fn pane_dropped(&mut self, pane: crate::model::layout::PaneId, x: f32, y: f32) {
        let onto = self.ui_mut().pane_onto.take();
        let over_strip = self.ui().scene.strip_row.is_some_and(|r| r.contains(x, y));
        use crate::model::workspace::PrivateSlot;
        let result = match (over_strip, self.ui().scene.strip_drop, onto) {
            // An Owner's pane of a shared session: its terminal goes
            // to a private session, its group where it was let go;
            // anywhere else it goes back.
            (true, Some(scene::StripDrop::Group(before)), _) => {
                let slot = before.map(PrivateSlot::BeforeGroupOf).unwrap_or(PrivateSlot::End);
                self.workspace.move_to_private(pane, slot)
            }
            (_, _, _) if self.workspace.goes_private(pane) => Ok(()),
            (true, Some(scene::StripDrop::At(Some(before))), _) => {
                self.workspace.pane_to_tab(pane, crate::model::workspace::TabSlot::Before(before)).map(|_| ())
            }
            (true, _, _) => self.workspace.pane_to_tab(pane, crate::model::workspace::TabSlot::End).map(|_| ()),
            (false, _, Some((onto, side))) => self.workspace.move_pane(pane, onto, side),
            (false, _, None) => Ok(()),
        };
        if let Err(why) = result {
            self.workspace.say_on(pane, why);
        }
        self.redraw();
    }

    /// A group of pins dragged and let go at `(x, y)`: it moves there,
    /// among the top level only.
    fn pin_group_dropped(
        &mut self,
        machine: &crate::model::machines::MachineId,
        group: yori_client::GroupId,
        x: f32,
        y: f32,
    ) {
        let dragged = yori_client::PinItem::Group(group);
        if let Some(files::PinDrop::Place { before, group: None, .. }) =
            files::pin_drop(&self.ui().scene, &self.workspace, machine, dragged, x, y)
            && let Err(why) = self.workspace.place_pin(machine, dragged, before, None)
        {
            self.workspace.say(why);
        }
        self.ui_mut().pin_line = None;
        self.redraw();
    }

    /// A machine's row dragged and let go at `(x, y)`: it moves among the
    /// machines, onto the row it's let go over (this device's own order).
    fn machine_dropped(&mut self, id: &crate::model::machines::MachineId, x: f32, y: f32) {
        let over = self.ui().scene.hits.iter().rev().find_map(|h| match &h.target {
            Target::Machine(m) if h.rect.contains(x, y) => Some(m.clone()),
            _ => None,
        });
        let to = over.and_then(|m| self.workspace.machines.owned().position(|o| o.id == m));
        if let Some(to) = to {
            let from = self.workspace.machines.owned().position(|o| &o.id == id).unwrap_or(0);
            let to = if to > from { to + 1 } else { to };
            if self.workspace.machines.move_row(id, to) {
                self.workspace.layout_changed = true;
            }
        }
        self.redraw();
    }

    fn release_pre_drag(&mut self, button: yori_vt::MouseButton) -> bool {
        if self.layout_in_transition() {
            let ui = self.wins.entry(self.ui_current).or_default();
            cancel_transition_drag(&mut self.workspace, &mut ui.drag);
            return true;
        }
        if matches!(self.ui().drag, Some(Drag::Layout(_))) {
            if button == yori_vt::MouseButton::Left {
                self.release_layout();
            }
            return true;
        }
        if self.layout_captures() {
            self.ui_mut().drag = None;
            return true;
        }
        self.panel_release(button) || self.browser_pointer_up(button)
    }
}

fn cancel_transition_drag(w: &mut crate::model::workspace::Workspace, drag: &mut Option<Drag>) {
    if matches!(drag, Some(Drag::Layout(_))) {
        w.layouts.copies.editor.cancel_drag();
    }
    *drag = None;
}

#[test]
fn another_windows_transition_preserves_the_drop_indicator() {
    use crate::model::{blocks::Side, workspace::tests::connected};
    let mut w = connected(None, vec![]);
    w.layouts.copies.editor.drop = Some(("files".into(), Side::Top));
    let mut drag = Some(Drag::Edge("sidebar".into()));
    cancel_transition_drag(&mut w, &mut drag);
    assert!(drag.is_none() && w.layouts.copies.editor.drop.is_some());
}
