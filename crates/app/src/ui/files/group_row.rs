//! A group of pins' row in the sidebar: its mark and name, outlined
//! while a dragged pin would join it, and the field it is renamed in.

use super::super::canvas::Canvas;
use super::super::scene::{Target, baseline};
use super::super::text::Face;
use super::{Editing, group_icon, text};
use crate::language::Theirs;
use crate::language::messages::files;
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use yori_client::{GroupId, PinItem};

/// The group a row draws.
pub(in crate::ui) struct GroupRow<'a> {
    /// Its machine.
    pub machine: &'a MachineId,
    /// The group.
    pub group: GroupId,
    /// Its name.
    pub name: &'a str,
}

/// One group's row in `row`; `on` its machine's name. No quick actions: a
/// group only arranges pins, and no words but its name: its mark says
/// it's a group, and whether its pins show under it whether it's open.
pub(super) fn group_row(c: &mut Canvas, row: Rect, g: &GroupRow, e: &Editing, on: &str) {
    let ui = c.ui();
    let target = Target::Group { machine: g.machine.clone(), group: g.group };
    let hovered = c.look.hover.as_ref() == Some(&target);
    let onto = e.dragging.is_some_and(|(_, over)| over == Some(PinItem::Group(g.group)));
    if hovered {
        c.s.rect(row, ui.selected.with_alpha(0.8), super::super::row_look::RADIUS);
    }
    if onto {
        c.s.boxed(row, ui.selected.with_alpha(0.8), ui.accent, 1.0, super::super::row_look::RADIUS);
    }
    group_icon(c.s, row.x + 6.0, row.y + (row.h - 11.0) / 2.0, 11.0, ui.label);
    let nx = row.x + 26.0;
    if let Some((_, typed)) = e.renaming.filter(|(id, _)| *id == g.group) {
        return renaming(c, row, g, typed);
    }
    let base = super::super::sidebar::text_size(c.look);
    let shown = c.fonts.fit(Face::UiMedium, base, g.name, (row.right() - 4.0 - nx).max(0.0));
    let colour = if hovered { ui.text } else { ui.secondary };
    let b = baseline(c.fonts, Face::UiMedium, base, row.y, row.h);
    text(c.s, nx, b, Face::UiMedium, base, colour, c.look.show(Theirs::name(shown)));
    c.s.hit_area(row, target, c.look.show(files::group_on(Theirs::name(g.name), Theirs::name(on))));
}

/// Renaming: a field in the row, the accent's ring, the caret after the
/// text.
fn renaming(c: &mut Canvas, row: Rect, g: &GroupRow, typed: &str) {
    let ui = c.ui();
    let base = super::super::sidebar::text_size(c.look);
    let nx = row.x + 26.0;
    let field = Rect::new(nx - 4.0, row.y + (row.h - 22.0) / 2.0, (row.right() - 6.0 - nx + 4.0).max(0.0), 22.0);
    c.s.boxed(field, ui.field, ui.accent, 1.0, 5.0);
    let shown = c.fonts.fit(Face::UiMedium, base, typed, (field.w - 14.0).max(0.0));
    let tw = c.fonts.measure(Face::UiMedium, base, &shown);
    let b = baseline(c.fonts, Face::UiMedium, base, row.y, row.h);
    text(c.s, nx, b, Face::UiMedium, base, ui.text, c.look.show(Theirs::typed(shown)));
    c.s.rect(Rect::new(nx + tw + 1.0, row.y + (row.h - 14.0) / 2.0, 1.5, 14.0), ui.accent, 0.0);
    c.s.unnamed_area(field, Target::GroupName { machine: g.machine.clone(), group: g.group });
}
