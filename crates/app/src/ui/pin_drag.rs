//! Dragging pins and groups of pins in the sidebar: what a dragged one would
//! join or where it would go, and where it lands.

use super::{App, Drag, files};
use yori_client::PinItem;

impl App {
    /// A pin or a group of pins held and moved to `(x, y)`: past 4 px it is
    /// dragged, and what a pin would join or the line either would go to is
    /// drawn.
    pub(super) fn pin_dragged(&mut self, x: f32, y: f32) {
        let (machine, item, from, moved) = match &self.ui().drag {
            Some(Drag::Pin(m, pin, from, moved)) => (m.clone(), PinItem::Pin(*pin), *from, *moved),
            Some(Drag::PinGroup(m, group, from, moved)) => (m.clone(), PinItem::Group(*group), *from, *moved),
            _ => return,
        };
        if !moved && (x - from.0).hypot(y - from.1) <= 4.0 {
            return;
        }
        let drop = files::pin_drop(&self.ui().scene, &self.workspace, &machine, item, x, y);
        if let PinItem::Pin(_) = item {
            self.ui_mut().pin_over = joins(item, drop);
        }
        self.ui_mut().pin_line = match drop {
            Some(files::PinDrop::Place { line, .. }) => Some(line),
            _ => None,
        };
        self.ui_mut().drag = Some(match item {
            PinItem::Pin(pin) => Drag::Pin(machine, pin, from, true),
            PinItem::Group(group) => Drag::PinGroup(machine, group, from, true),
        });
        self.redraw();
    }

    /// A pin dragged and let go at `(x, y)`:
    /// between rows it moves there; onto a pin or a group's middle it
    /// joins it; onto its machine's row, out of its group.
    pub(super) fn pin_dropped(
        &mut self,
        machine: &crate::model::machines::MachineId,
        pin: yori_client::PinId,
        x: f32,
        y: f32,
    ) {
        let dragged = yori_client::PinItem::Pin(pin);
        let result = match files::pin_drop(&self.ui().scene, &self.workspace, machine, dragged, x, y) {
            Some(files::PinDrop::Join(onto)) => self.workspace.drop_pin(machine, pin, onto),
            Some(files::PinDrop::Place { before, group, .. }) => {
                self.workspace.place_pin(machine, dragged, before, group)
            }
            Some(files::PinDrop::Out) => self.workspace.ungroup(machine, pin),
            None => Ok(()),
        };
        if let Err(why) = result {
            self.workspace.say(why);
        }
        self.ui_mut().pin_over = None;
        self.ui_mut().pin_line = None;
        self.redraw();
    }
}

/// What `item`, dropped as `drop` says, would join: another pin or group.
fn joins(item: PinItem, drop: Option<files::PinDrop>) -> Option<PinItem> {
    match drop {
        Some(files::PinDrop::Join(onto)) if onto != item => Some(onto),
        _ => None,
    }
}
