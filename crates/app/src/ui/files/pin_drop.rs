//! Where a pin or a group being dragged in the sidebar would go: between
//! rows, into a group or out of one. Its own module as
//! the drag's geometry, apart from drawing the rows.

use crate::model::files::group_of;
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Scene, Target};
use yori_client::{GroupId, PinId, PinItem};

/// Where a pin or a group being dragged would go if let go now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PinDrop {
    /// Onto a pin or a group's middle: the pin joins it.
    Join(PinItem),
    /// Between rows: before `before` (`None`: at the end) at the top, or in
    /// group `group`; `line` where the accent's line is drawn.
    Place {
        /// What it goes before there.
        before: Option<PinItem>,
        /// The group it goes in, if it goes in one.
        group: Option<GroupId>,
        /// The line drawn while it's there.
        line: Rect,
    },
    /// Onto its machine's row: out of its group.
    Out,
}

/// [`PinDrop`] for `dragged` (a pin or a group of `machine`) over
/// `(x, y)`, from the rows as last drawn: a pin row's top or bottom
/// third, a group row's top half, places it before or after that row; a
/// pin row's middle, or a group row's lower half, joins it (a pin only;
/// a group dragged there goes after it). A group goes only among the top
/// level: over a pin in a group it goes before or after that group.
pub fn pin_drop(
    s: &Scene,
    w: &Workspace,
    machine: &crate::model::machines::MachineId,
    dragged: PinItem,
    x: f32,
    y: f32,
) -> Option<PinDrop> {
    use yori_client::Pinned;
    let hit = s.hits.iter().rev().find(|h| {
        h.rect.contains(x, y)
            && matches!(&h.target, Target::Pin { machine: m, .. } | Target::Group { machine: m, .. } | Target::Machine(m) if m == machine)
    })?;
    let shown = w.shown_pins(machine);
    let is_group = matches!(dragged, PinItem::Group(_));
    let item = match &hit.target {
        Target::Pin { pin, .. } => PinItem::Pin(*pin),
        Target::Group { group, .. } => PinItem::Group(*group),
        _ => {
            let in_group = matches!(dragged, PinItem::Pin(p) if group_of(&shown, p).is_some());
            return in_group.then_some(PinDrop::Out);
        }
    };
    let frac = ((y - hit.rect.y) / hit.rect.h.max(1.0)).clamp(0.0, 1.0);
    // The row's container (the top, or a group) and the items in it.
    let group_of_item = match item {
        PinItem::Pin(p) => group_of(&shown, p).map(|g| g.id),
        PinItem::Group(_) => None,
    };
    // A group dragged over a grouped pin: that pin's group stands for it.
    let (item, container, rect) = match (is_group, group_of_item) {
        (true, Some(g)) => {
            let rect = s
                .hits
                .iter()
                .find(|h| matches!(&h.target, Target::Group { group, .. } if *group == g))
                .map_or(hit.rect, |h| h.rect);
            (PinItem::Group(g), None, rect)
        }
        _ => (item, group_of_item, hit.rect),
    };
    let siblings: Vec<PinItem> = match container {
        None => shown
            .iter()
            .map(|i| match i {
                Pinned::Pin(p) => PinItem::Pin(p.id),
                Pinned::Group(g) => PinItem::Group(g.id),
            })
            .collect(),
        Some(g) => shown
            .iter()
            .find_map(|i| match i {
                Pinned::Group(x) if x.id == g => Some(x.pins.iter().map(|p| PinItem::Pin(p.id)).collect()),
                _ => None,
            })
            .unwrap_or_default(),
    };
    let after = |it: PinItem| siblings.iter().position(|x| *x == it).and_then(|i| siblings.get(i + 1)).copied();
    let line = |top: bool| Rect::new(rect.x, if top { rect.y - 1.0 } else { rect.bottom() - 1.0 }, rect.w, 2.0);
    let (top, bottom) = match (item, is_group) {
        (PinItem::Pin(_), false) => (frac < 0.3, frac > 0.7),
        (PinItem::Group(_), false) => (frac < 0.35, false),
        (_, true) => (frac < 0.5, frac >= 0.5),
    };
    if top {
        Some(PinDrop::Place { before: Some(item), group: container, line: line(true) })
    } else if bottom {
        Some(PinDrop::Place { before: after(item), group: container, line: line(false) })
    } else {
        Some(PinDrop::Join(item))
    }
}

/// The pin or group a dragged pin is over, at `(x, y)`, from what was
/// last drawn: what it would join, on its own machine only.
pub fn drop_target(s: &Scene, machine: &crate::model::machines::MachineId, x: f32, y: f32) -> Option<Target> {
    s.hits.iter().rev().find(|h| h.rect.contains(x, y)).map(|h| h.target.clone()).filter(|t| match t {
        Target::Pin { machine: m, .. }
        | Target::PinTerminal { machine: m, .. }
        | Target::PinAgent { machine: m, .. }
        | Target::PinEditor { machine: m, .. }
        | Target::GroupEditor { machine: m, .. }
        | Target::Group { machine: m, .. }
        | Target::GroupTerminal { machine: m, .. }
        | Target::PinUnpin { machine: m, .. }
        // Dropped on its machine's row, a pin leaves its group (the
        // "Pinned" label it was dropped on is gone).
        | Target::Machine(m) => m == machine,
        _ => false,
    })
}

/// What a dragged pin would join, over `target`.
pub fn joins(target: &Target) -> Option<PinItem> {
    match target {
        Target::Pin { pin, .. }
        | Target::PinTerminal { pin, .. }
        | Target::PinAgent { pin, .. }
        | Target::PinUnpin { pin, .. }
        | Target::PinEditor { pin, .. } => Some(PinItem::Pin(*pin)),
        Target::Group { group, .. } | Target::GroupTerminal { group, .. } | Target::GroupEditor { group, .. } => {
            Some(PinItem::Group(*group))
        }
        _ => None,
    }
}

/// Whether `pin` of `machine` is in a group now.
pub fn in_group(w: &Workspace, machine: &crate::model::machines::MachineId, pin: PinId) -> bool {
    group_of(&w.shown_pins(machine), pin).is_some()
}
