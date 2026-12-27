//! A surface's list: its heading, an entry a row, a group's own indented in a
//! well under it, and what a drag would do to them.

pub(super) mod layout;
mod row;

use super::controls::{BUTTON, Button, Kind, Shades, centred, dashed, set, text};
use super::drag::{QuickDrag, Verdict};
use super::{Hit, Page, surfaces};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Landing, MAX_PLACED};
use crate::ui::canvas::Canvas;
use crate::ui::text::Face;
use layout::ListLayout;

/// The heading over the list.
const HEAD: f32 = 52.0;

/// Draw the list in `at`, from its top: where it ends.
pub(super) fn draw(c: &mut Canvas, page: Page, at: Rect) -> f32 {
    let read = &page.w.quick_actions;
    heading(c, page, at);
    let layout = ListLayout::new(&read.file, read.surface, &read.shut, (at.x, at.y + HEAD, at.w));
    if layout.blocks.is_empty() {
        empty(c, layout.area);
    }
    for block in &layout.blocks {
        row::block(c, page, block);
    }
    drop_mark(c, page, &layout);
    let bottom = foot(c, page, Rect { y: layout.area.bottom() + 8.0, ..at });
    if let Some(drawn) = &mut c.s.quick_actions {
        drawn.list = Some(layout);
    }
    bottom
}

fn heading(c: &mut Canvas, page: Page, at: Rect) {
    let (ui, surface) = (c.ui(), page.w.quick_actions.surface);
    let covers = c.s.quick_actions.as_ref().is_some_and(|d| d.covers);
    let new_group =
        Button { words: "New group", label: "New group", hit: Hit::NewGroup, kind: Kind::Plain, adds: true };
    let add = Button { words: "Add", label: "Add an action", hit: Hit::AddTo(None), kind: Kind::Plain, adds: true };
    let mut x = at.right();
    for button in [covers.then_some(add), Some(new_group)].into_iter().flatten() {
        let width = button.width(c);
        x -= width;
        button.draw(c, Rect::new(x, at.y, width, BUTTON));
        x -= 6.0;
    }
    let room = x - at.x - 6.0;
    let (title, quiet) = (set(c, Face::UiSemibold, 15.0, ui.text), set(c, Face::Ui, 12.0, ui.label));
    text(c, Rect::new(at.x, at.y - 1.0, room, 21.0), title, surfaces::heading(surface));
    let is_full = page.w.quick_actions.file.items(surface, None).len() >= MAX_PLACED;
    let full = if is_full { format!(" Full: {MAX_PLACED} is the most.") } else { String::new() };
    text(c, Rect::new(at.x, at.y + 20.0, room, 18.0), quiet, &format!("{}{full}", surfaces::whereabouts(surface)));
}

fn empty(c: &mut Canvas, at: Rect) {
    let ui = c.ui();
    dashed(c, at, Shades::of(ui).edge);
    let (bold, quiet) = (set(c, Face::UiSemibold, 13.0, ui.text), set(c, Face::Ui, 13.0, ui.label));
    let middle = at.y + at.h / 2.0;
    centred(c, Rect::new(at.x, middle - 20.0, at.w, 20.0), bold, "Nothing here yet");
    let how = "Drag an action in, or press one to add it.";
    centred(c, Rect::new(at.x + 8.0, middle, at.w - 16.0, 20.0), quiet, how);
}

/// Under the list: how to use it, and undoing and resetting it.
fn foot(c: &mut Canvas, page: Page, at: Rect) -> f32 {
    let read = &page.w.quick_actions;
    let mut links = Vec::new();
    if read.can_undo() {
        links.push(Button { words: "Undo", label: "Undo", hit: Hit::Undo, kind: Kind::Link, adds: false });
    }
    if read.can_redo() {
        links.push(Button { words: "Redo", label: "Redo", hit: Hit::Redo, kind: Kind::Link, adds: false });
    }
    let reset = format!("Reset {}", read.surface.label());
    if read.file.items(read.surface, None) != read.surface.default_list() {
        links.push(Button { words: "Reset", label: &reset, hit: Hit::Reset, kind: Kind::Link, adds: false });
    }
    let mut right = at.right();
    for link in links.into_iter().rev() {
        let width = link.width(c);
        link.draw(c, Rect::new(right - width, at.y, width, 22.0));
        right -= width + 16.0;
    }
    let quiet = set(c, Face::Ui, 12.0, c.ui().label);
    let how = "Drag to reorder. Drop one on another to group them.";
    text(c, Rect::new(at.x, at.y, right - at.x, 22.0), quiet, how);
    at.y + 22.0
}

/// The gap a drag would land in, as a line: red where it can't.
fn drop_mark(c: &mut Canvas, page: Page, layout: &ListLayout) {
    let ui = c.ui();
    let (aim, colour) = match page.drag.map(QuickDrag::verdict) {
        Some(Verdict::Goes(aim)) => (aim, ui.focus),
        Some(Verdict::Refused(aim, _)) => (aim, ui.needs_you_text),
        _ => return,
    };
    let Landing::At(slot) = &aim.landing else { return };
    if aim.whole {
        return;
    }
    if let Some(line) = layout.line_at(slot) {
        c.s.rect(line, colour, 1.5);
        c.s.dot(line.x, line.y + 1.5, 11.0, colour);
    }
}
