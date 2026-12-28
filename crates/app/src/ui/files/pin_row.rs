//! A pin's row in the sidebar: its filled pushpin (a click unpins it),
//! its folder's name (a click on the row shows or hides its files), "missing"
//! when its daemon said the folder isn't there, and, hovered, its quick
//! actions (resolved from `actions.toml`, capped at 4 or 3 narrow, with `···`
//! for the rest).

use super::super::canvas::Canvas;
use super::super::quick_actions::{draw_action_look, draw_dots};
use super::super::quick_actions_group::draw_caret_down;
use super::super::scene::{Look, Scene, Target, baseline};
use super::super::text::Face;
use super::{Editing, pin_icon, text};
use crate::language::messages::files;
use crate::language::{Message, Said, Theirs};
use crate::model::blocks::{self, Places};
use crate::model::files::pin_name;
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::quick_actions::Placed;
use crate::model::sidebar::CHILD;
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{ActionRow, MoreAnchor, PressedAt, QuickButton, inline_cap, split_inline};
use std::path::Path;
use yori_client::{GroupId, PinId, PinItem};

/// A quick action's button, a group's wider button, and the gap between two.
const BUTTON: f32 = 22.0;
const GROUP_BUTTON: f32 = 32.0;
const BUTTON_GAP: f32 = 2.0;

/// The pin a row draws.
pub(in crate::ui) struct PinRow<'a> {
    /// Its machine.
    pub machine: &'a MachineId,
    /// The pin.
    pub pin: PinId,
    /// Its folder there.
    pub folder: &'a Path,
    /// Its group, if it's in one.
    pub group: Option<GroupId>,
    /// Its files are shown under it.
    pub open: bool,
}

/// One pin's row in `row`.
pub(super) fn pin_row(c: &mut Canvas, w: &Workspace, row: Rect, p: &PinRow, e: &Editing) {
    // In a group, its icon under the group's name.
    let x = row.x + if p.group.is_some() { CHILD } else { 0.0 };
    let r = Rect::new(x, row.y, row.right() - x, row.h);
    let action_row = ActionRow::Pin { machine: p.machine.clone(), pin: p.pin };
    let row_target = Target::Pin { machine: p.machine.clone(), pin: p.pin };
    let unpin_target = Target::PinUnpin { machine: p.machine.clone(), pin: p.pin };
    let row_menu_open = w.row_has_quick_menu(&action_row);
    let more_open = w.win().quick_more.as_ref().is_some_and(|m| m.from == MoreAnchor::Row(action_row.clone()));
    let name = pin_name(p.folder);
    let on = w.machines.get(p.machine).map(|m| m.name.clone()).unwrap_or_default();
    let buttons = ButtonsRow { row: &action_row, rect: r, name: &name, on: &on };
    let placed = place_buttons(w, &c.s.places, buttons);
    let hovered = row_menu_open || is_hovered(c.look, &row_target, &unpin_target, &placed);
    let lifted = e.dragging.is_some_and(|(d, _)| d == p.pin);
    let onto = e.dragging.is_some_and(|(d, over)| d != p.pin && over == Some(PinItem::Pin(p.pin)))
        || e.drop_highlight.is_some_and(
            |h| matches!(h, super::super::sidebar_drop::DropHighlight::Pin(m, id) if m == p.machine && *id == p.pin),
        );
    draw_pin_chrome(c, r, hovered, lifted, onto);
    let alpha = if lifted { 0.5 } else { 1.0 };
    let unpin_rect = pushpin(c, r, &unpin_target, hovered, alpha);
    let is_missing = w.files.missing.contains(&(p.machine.clone(), p.folder.to_path_buf()));
    let open_group = w.win().quick_group.as_ref().filter(|g| g.at == PressedAt::Row(action_row)).map(|g| g.id.as_str());
    let right = PinRight { hovered, more_open, open_group, is_missing };
    let end = draw_pin_right(c, r, &placed, &right);
    let base = super::super::sidebar::text_size(c.look);
    let nx = r.x + 6.0 + 12.0 + 8.0;
    let shown = c.fonts.fit(Face::Ui, base, &name, (end - nx).max(0.0));
    let colour = if hovered { c.ui().text } else { c.ui().secondary };
    let b = baseline(c.fonts, Face::Ui, base, r.y, r.h);
    text(c.s, nx, b, Face::Ui, base, colour.with_alpha(alpha), c.look.show(Theirs::name(shown)));
    c.s.hit_area(r, row_target, c.look.show(row_tip(&name, &on, p.open)));
    push_placed_hits(c.s, c.look, &placed);
    c.s.hit_area(unpin_rect, unpin_target, c.look.show(files::unpin_on(Theirs::name(&name), Theirs::name(&on))));
}

fn draw_pin_chrome(c: &mut Canvas, r: Rect, hovered: bool, lifted: bool, onto: bool) {
    let ui = c.ui();
    if hovered && !lifted {
        c.s.rect(r, ui.selected.with_alpha(0.8), super::super::row_look::RADIUS);
    }
    if onto {
        c.s.boxed(r, ui.selected.with_alpha(0.8), ui.accent, 1.0, super::super::row_look::RADIUS);
    }
}

struct PinRight<'a> {
    hovered: bool,
    more_open: bool,
    open_group: Option<&'a str>,
    is_missing: bool,
}

fn draw_pin_right(c: &mut Canvas, r: Rect, placed: &PlacedRow, state: &PinRight<'_>) -> f32 {
    if state.hovered && !placed.is_empty() {
        draw_placed(c, placed, state.more_open, state.open_group);
        placed.leftmost() - 4.0
    } else if state.is_missing {
        missing(c, r)
    } else {
        r.right() - 4.0
    }
}

/// The row's tooltip: what its click does to its files now.
fn row_tip(name: &str, on: &str, open: bool) -> Message {
    let (name, on) = (Theirs::name(name), Theirs::name(on));
    if open { files::pin_hides(name, on) } else { files::pin_shows(name, on) }
}

/// One placed button on a sidebar row: its rect, click target, tooltip, and
/// either a quick action or the `···` overflow trigger.
pub(in crate::ui) struct PlacedSlot {
    pub rect: Rect,
    pub target: Target,
    pub tip: Said,
    pub button: Option<QuickButton>,
}

/// The buttons laid out left-to-right at the right edge of a sidebar row.
pub(in crate::ui) struct PlacedRow(pub Vec<PlacedSlot>);

impl PlacedRow {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn leftmost(&self) -> f32 {
        self.0.first().map_or(0.0, |s| s.rect.x)
    }
}

/// A sidebar row that has buttons.
pub(in crate::ui) struct ButtonsRow<'a> {
    /// What they act on.
    pub row: &'a ActionRow,
    /// Where it is.
    pub rect: Rect,
    /// What it is called, and the machine it is on.
    pub name: &'a str,
    pub on: &'a str,
}

/// Resolve and position a row's inline quick action buttons (plus `···` if
/// overflowed) at its right edge, left-to-right in list order: as many as fit
/// in the sidebar at `places`, where the row is being drawn.
pub(in crate::ui) fn place_buttons(w: &Workspace, places: &Places, buttons: ButtonsRow) -> PlacedRow {
    let ButtonsRow { row, rect, name, on } = buttons;
    let at = PressedAt::Row(row.clone());
    let all = w.quick_buttons(row.surface(), &at);
    let sw = places.spot(blocks::SIDEBAR).map_or(0.0, |sidebar| sidebar.slot.w);
    let (inline, overflow) = split_inline(all, inline_cap(sw));
    let count = inline.len() + usize::from(!overflow.is_empty());
    if count == 0 {
        return PlacedRow(Vec::new());
    }
    let width_of = |b: &QuickButton| if b.does.is_group() { GROUP_BUTTON } else { BUTTON };
    let buttons_w: f32 = inline.iter().map(width_of).sum::<f32>() + if overflow.is_empty() { 0.0 } else { BUTTON };
    let total_w = buttons_w + (count.saturating_sub(1)) as f32 * BUTTON_GAP;
    let start_x = rect.right() - 4.0 - total_w;
    let y = rect.y + (rect.h - BUTTON) / 2.0;
    let mut slots = Vec::with_capacity(count);
    let mut x = start_x;
    for button in inline {
        let w = width_of(&button);
        let slot_rect = Rect::new(x, y, w, BUTTON);
        let target = match (&button.placed, button.does.is_group()) {
            (Placed::Action(id), true) => Target::QuickGroup(id.clone(), at.clone(), slot_rect),
            _ => Target::QuickAction(button.placed.clone(), at.clone()),
        };
        slots.push(PlacedSlot { rect: slot_rect, target, tip: button.tip.clone(), button: Some(button) });
        x += w + BUTTON_GAP;
    }
    if !overflow.is_empty() {
        let slot_rect = Rect::new(x, y, BUTTON, BUTTON);
        let target = Target::MoreActions(MoreAnchor::Row(row.clone()), slot_rect);
        let tip = Said::AsSent(format!("More quick actions for {name} on {on}"));
        slots.push(PlacedSlot { rect: slot_rect, target, tip, button: None });
    }
    PlacedRow(slots)
}

/// Whether the pointer is over `row`, `extra`, or any placed button.
pub(super) fn is_hovered(look: &Look, row: &Target, extra: &Target, placed: &PlacedRow) -> bool {
    let hover = look.hover.as_ref();
    hover == Some(row) || hover == Some(extra) || placed.0.iter().any(|s| hover == Some(&s.target))
}

/// Draw the placed buttons while the row is hovered (or its popover is open).
pub(in crate::ui) fn draw_placed(c: &mut Canvas, placed: &PlacedRow, more_open: bool, open_group: Option<&str>) {
    for slot in &placed.0 {
        let hovered = c.look.hover.as_ref() == Some(&slot.target);
        match &slot.button {
            Some(button) => draw_placed_button(c, slot.rect, button, hovered, open_group),
            None => draw_placed_more(c, slot.rect, hovered || more_open),
        }
    }
}

fn draw_placed_button(c: &mut Canvas, rect: Rect, button: &QuickButton, hovered: bool, open_group: Option<&str>) {
    let ui = c.ui();
    let dimmed = button.dimmed.is_some();
    let is_open = matches!(&button.placed, Placed::Action(id) if open_group == Some(id.as_str()));
    if (hovered && !dimmed) || is_open || (button.lit && !dimmed) {
        c.s.rect(rect, ui.selected, 5.0);
    }
    let icon = Rect::new(rect.x + 4.0, rect.y + 4.0, 14.0, 14.0);
    draw_action_look(c, &button.look, icon, dimmed);
    if button.does.is_group() {
        let caret = if dimmed { ui.muted.with_alpha(0.45) } else { ui.secondary };
        draw_caret_down(c.s, rect.right() - 6.0, rect.y + rect.h / 2.0, caret);
    }
}

fn draw_placed_more(c: &mut Canvas, rect: Rect, lit: bool) {
    let ui = c.ui();
    if lit {
        c.s.rect(rect, ui.selected, 5.0);
    }
    let colour = if lit { ui.text } else { ui.muted };
    draw_dots(c.s, rect, colour);
}

/// Register the hit areas for the placed buttons above the row's hit area.
pub(in crate::ui) fn push_placed_hits(s: &mut Scene, look: &Look, placed: &PlacedRow) {
    for slot in &placed.0 {
        s.hit_area(slot.rect, slot.target.clone(), look.show(slot.tip.clone()));
    }
}

/// Its pushpin, filled: where it is, for its click.
fn pushpin(c: &mut Canvas, r: Rect, unpin_target: &Target, hovered: bool, alpha: f32) -> Rect {
    let ui = c.ui();
    let unpin_rect = Rect::new(r.x + 1.0, r.y + (r.h - BUTTON) / 2.0, BUTTON, BUTTON);
    let over = c.look.hover.as_ref() == Some(unpin_target);
    if over {
        c.s.rect(unpin_rect, ui.selected, 5.0);
    }
    let colour = if over {
        ui.text
    } else if hovered {
        ui.muted
    } else {
        ui.label
    };
    pin_icon(c.s, unpin_rect.x + 6.0, unpin_rect.y + 6.0, 10.0, true, colour.with_alpha(alpha));
    unpin_rect
}

/// "missing" at the row's end: where its name must end.
fn missing(c: &mut Canvas, r: Rect) -> f32 {
    let small = super::super::sidebar::text_size(c.look) * 11.0 / 26.0 * 2.0;
    let end = r.right() - 4.0;
    let meta = c.look.show(files::missing());
    let mw = c.fonts.measure(Face::Ui, small, meta.text());
    let b = baseline(c.fonts, Face::Ui, small, r.y, r.h);
    text(c.s, end - 2.0 - mw, b, Face::Ui, small, c.ui().needs_you_text, meta);
    end - mw - 10.0
}
