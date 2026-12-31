//! What one frame draws, built from the model: the sidebar, tab strip and
//! pane cards, as a list of shapes and text in logical pixels, plus where
//! each clickable thing is. No GPU here, so layout is tested without a
//! window; `gpu` turns a scene into pixels, for the window and for `shot`.

mod access;
mod background;
pub(super) use background::Ink;
pub use background::Painted;
mod draggable;
mod driver_card;
mod frame;
mod icons;
mod item;
mod items;
mod layers;
mod lifted;
mod pane_card;
mod pane_overlays;
mod strip_drag;
mod tab_strip;
mod target;

use super::text::{Face, Fonts};
use crate::language::{Languages, Shown};
use crate::model::blocks::{Block, NodeId, Places};
use crate::model::keymap::Platform;
use crate::model::layout::{PaneId, Rect, TabId};
use crate::model::theme::{Rgba, Theme};
use crate::model::workspace::{Geometry, Workspace};
use crate::model::{chat, shells};
pub(super) use frame::Frame;
pub use frame::build;
pub(super) use frame::{Drawing, build_at_scale};
pub(super) use icons::{cog, globe, half_disc, magnifier, mark, note, rings, screen};
pub use item::Item;
pub(super) use layers::Layer;
use std::sync::Arc;
pub use strip_drag::{StripDrag, StripDrop};
pub use target::Target;

/// How much of its colour a group shown from the launch cache keeps
/// (dimmed until its machine answers).
const DIMMED: f32 = 0.5;
/// A catalog program's mark in a tab, as in its pane bar.
const TAB_MARK: f32 = 12.0;
/// A tab showing its title, but for the title: 10 px in,
/// the icon, 6 px, then after the title 6 px, its 16 px x and 5 px.
const TAB_OPEN: f32 = 10.0 + TAB_MARK + 6.0 + 6.0 + 16.0 + 5.0;

/// `rect` cut to `area`, if anything of it is left.
pub(super) fn clip(rect: Rect, area: Rect) -> Option<Rect> {
    let (x0, x1) = (rect.x.max(area.x), rect.right().min(area.right()));
    let (y0, y1) = (rect.y.max(area.y), rect.bottom().min(area.bottom()));
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

/// Where a clickable thing is, and what it's called (its tooltip and label).
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Where.
    pub rect: Rect,
    /// What it is.
    pub target: Target,
    /// Its name, for a tooltip and screen readers; empty for none.
    pub label: Shown,
    /// The node of the window it is in, where that may be drawn twice.
    pub node: Option<NodeId>,
}

/// One frame.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub(super) layout_overlay: Option<super::layout_editor::Overlay>,
    pub(super) backdrops: Vec<super::readable::Layer>,
    pub(super) reading: Vec<super::readable::Area>,
    pub(super) access: access::Access,
    pub(super) window_id: Option<crate::model::layout::WindowId>,
    pub(super) painted: f64,
    pub(super) paint_commands: usize,
    pub(super) device_scale: f32,
    pub(super) pane_start: usize,
    pub(super) over_budget: bool,
    /// The window's logical size.
    pub size: (f32, f32),
    /// The background.
    pub clear: Rgba,
    pub(super) kind: crate::model::layouts::window::WindowKind,
    /// Where each block was drawn: what the pointer goes by, as it does by
    /// `hits`, whatever the model has come to since.
    pub places: Arc<Places>,
    /// What to draw, back to front.
    pub items: items::Items,
    /// What can be clicked, later ones on top.
    pub hits: Vec<Hit>,
    /// The pane that has the keyboard, whose row is lit in every list.
    pub(super) keyboard: Option<PaneId>,
    /// The node being drawn, which the hits then added are in.
    pub(super) drawing: Option<NodeId>,
    /// Terminal rows drawn.
    pub rows_drawn: u64,
    /// The focused pane's cursor cell, for the input method's candidate window.
    pub cursor: Option<Rect>,
    /// The part of the tab strip the tabs scroll in.
    pub strip: Option<Rect>,
    /// How far it is scrolled, held within what there is and, unless a
    /// tab or a group is being dragged, so that the selected tab is in view.
    pub strip_scroll: f32,
    /// The furthest it scrolls: what there is past its view, end to end.
    pub strip_most: f32,
    /// Every tab where it's drawn (scrolled out of view too), and whether
    /// it is wholly in view. A tab being dragged is where it would land.
    pub tabs: Vec<(TabId, Rect, bool)>,
    /// Where what's being dragged over the strip would land, as last drawn.
    pub strip_drop: Option<StripDrop>,
    /// The lifted tab, where it's drawn while dragged.
    pub lifted: Option<Rect>,
    /// The strip's whole row, its ends included: a pane let go over it
    /// becomes a tab.
    pub strip_row: Option<Rect>,
    /// Every group's label where it's drawn, by its first tab, and the
    /// label as drawn (shortened when the strip is full).
    pub labels: Vec<(TabId, Rect, String)>,
    /// Each pane bar drawn, and what it left out, in the order dropped.
    pub bars: Vec<(PaneId, Vec<&'static str>)>,
    /// Each pane bar's words of who drives, as drawn (shortened, never cut at
    /// the action).
    pub bar_words: Vec<(PaneId, String)>,
    /// Each pane's note, as drawn: its lines.
    pub notes: Vec<(PaneId, Vec<String>)>,
    /// The footer's message, as drawn.
    pub footer: Option<String>,
    /// The update pill, where it was drawn.
    pub update_pill: super::update_pill::Drawn,
    /// Jump anywhere's box at the strip's right end, and whether it is its
    /// magnifier alone (the owner, 2026-11-12).
    pub jump: Option<(Rect, bool)>,
    /// The strip's `+`, where the new-tab menu opens.
    pub new_tab: Option<Rect>,
    /// Each drop-down button drawn in the settings tab, by its row: where
    /// that row's list opens.
    pub dropdown_buttons: Vec<(crate::model::workspace::DropdownRow, Rect)>,
    /// How much taller the Share dialog is than the room it has: how far
    /// it may scroll, when it was drawn.
    pub share_overflow: f32,
    /// The last machine, or line of "See changes", the setup screen can be
    /// scrolled to start from.
    pub setup_last_line: usize,
    /// Each session history tab drawn, and the furthest its list may
    /// scroll (the first row from which the rest fill it), when it was
    /// drawn.
    pub history_most: Vec<(PaneId, usize)>,
    /// Each Markdown preview drawn, as it was laid out.
    pub(super) markdown: Vec<super::viewer_markdown::Drawn>,
    /// How far the settings tab's Machines section really scrolled, held
    /// within what there is, when it was drawn.
    pub machines_scroll: Option<f32>,
    /// How far the settings tab's App section really scrolled, when it
    /// was drawn.
    pub app_settings: Option<super::form::AppScroll>,
    /// Settings → Quick actions as drawn, for what is dragged there.
    pub(super) quick_actions: Option<super::quick_actions_settings::Drawn>,
    /// Catalogue keyboard order and the scroll offset that reveals each control.
    pub(super) extension_controls: Vec<(crate::panel::Hit, f32)>,
    /// The settings tab's rows, as drawn (`state`'s `settings.rows`).
    pub settings_rows: Vec<super::form::RowDrawn>,
    /// The fields of the snippets' form, as drawn.
    pub(super) snippet_fields: Vec<super::snippets::FieldDrawn>,
    /// Each machine's sidebar row, as drawn (`state`'s
    /// `sidebar.machines[].drawn`).
    pub machine_rows: Vec<super::sidebar::MachineRowDrawn>,
    /// What the Agents view drew, when it was.
    pub agents: Option<super::agents_view::Drawn>,
    /// The chat panel's list, when it was drawn: the
    /// furthest it scrolls, and how tall its view is.
    pub chat_most: Option<(f32, f32)>,
    /// How much taller a field open among the sidebar's rows makes them.
    pub sidebar_fields: f32,
    /// The helper shells side panel's body, when drawn: `(max_scroll, viewport_h)`.
    pub shells_most: Option<(f32, f32)>,
    /// The window's person card wasn't drawn: what it was opened from
    /// isn't drawn now, so it closes.
    pub person_card_lost: bool,
}

impl Scene {
    pub(super) fn transparent(&self) -> bool {
        self.kind.behind != crate::model::layouts::window::Behind::Solid
    }

    pub(super) fn clear_color(&self) -> Rgba {
        if self.transparent() { Rgba::default() } else { Rgba { a: 255, ..self.clear } }
    }

    /// The topmost thing at `(x, y)`.
    pub fn hit(&self, x: f32, y: f32) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(x, y))
    }

    /// The part of the window of the list being drawn.
    pub(super) fn list_slot(&self) -> Option<Rect> {
        Some(self.places.spot(self.drawing.as_ref()?)?.slot)
    }

    pub(super) fn rect(&mut self, rect: Rect, fill: Rgba, radius: f32) {
        self.items.push(Item::Rect { rect, fill, border: Rgba::default(), border_width: 0.0, radius });
    }

    pub(super) fn boxed(&mut self, rect: Rect, fill: Rgba, border: Rgba, border_width: f32, radius: f32) {
        self.items.push(Item::Rect { rect, fill, border, border_width, radius });
    }

    /// What the items drawn next are clipped to.
    pub(super) fn clip_now(&self) -> Option<Rect> {
        let last = self.items.iter().rev().find_map(|item| if let Item::Clip(to) = item { Some(*to) } else { None });
        last.flatten()
    }

    pub(super) fn dot(&mut self, cx: f32, cy: f32, d: f32, colour: Rgba) {
        self.rect(Rect::new(cx - d / 2.0, cy - d / 2.0, d, d), colour, d / 2.0);
    }

    pub(super) fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, colour: Rgba) {
        self.items.push(Item::Line { from, to, width, colour });
    }

    pub(super) fn triangle(&mut self, points: [(f32, f32); 3], colour: Rgba) {
        self.items.push(Item::Triangle { points, colour });
    }

    pub(super) fn hit_area(&mut self, rect: Rect, target: Target, label: impl Into<Shown>) {
        let node = self.drawing.clone();
        self.hits.push(Hit { rect, target, label: label.into(), node });
    }

    /// A place to click with nothing to call it: a card's own background,
    /// what's behind it, an edge to drag.
    pub(super) fn unnamed_area(&mut self, rect: Rect, target: Target) {
        self.hit_area(rect, target, Shown::default());
    }
}

/// Text placed in a box of `height` at `y`, centred on the face's height.
pub(super) fn baseline(fonts: &Fonts, face: Face, size: f32, y: f32, height: f32) -> f32 {
    let (ascent, descent) = fonts.metrics(face, size);
    (y + (height - (ascent + descent)) / 2.0 + ascent).round()
}

/// The look's sizes, in logical pixels.
pub mod size {
    /// The tab strip's height.
    pub const TAB_STRIP: f32 = 30.0;
    /// A tab.
    pub const TAB: f32 = 26.0;
    /// A pane's border.
    pub const BORDER: f32 = 1.0;
    /// Terminal line height, a multiple of the font size.
    pub const LINE_HEIGHT: f32 = 1.55;
}

/// Where everything goes for a window of `window` logical pixels: the
/// pane area and a pane's insides, for the model.
pub fn geometry(w: &Workspace, theme: &Theme, cell: (f32, f32)) -> Geometry {
    let placement = w.placement();
    let places = placement.places();
    let content = |block| places.first(block).map(|spot| spot.content);
    // Closed for want of room, or in none of the layout's blocks.
    let closed = |block| {
        let kept = places.drawn.iter().any(|place| place.block == Some(block));
        places.closed_blocks.contains(&block) || !kept
    };
    let chat = match (content(Block::Chat), w.chat_shown()) {
        (Some(rect), Some((_, panel))) => Some(chat::panel::PanelPlace::Beside(rect, panel.shows)),
        (_, shown) => (shown.is_some() && closed(Block::Chat)).then_some(chat::panel::PanelPlace::NoRoom),
    };
    let shells = match content(Block::Shells) {
        Some(rect) => Some(shells::PanelPlace::Beside(rect)),
        None => (w.shells_shown().is_some() && closed(Block::Shells)).then_some(shells::PanelPlace::NoRoom),
    };
    let measured = Geometry {
        pane_area: None,
        chat,
        shells,
        cell_w: cell.0,
        cell_h: cell.1,
        gap: theme.pane.gap,
        border: size::BORDER,
        bar: theme.pane.bar_height + 1.0,
        theme_bar: theme.pane.bar_height + 1.0,
        pad_y: theme.pane.padding_y,
        pad_x: theme.pane.padding_x,
    };
    let measured = placement.views().tab.as_ref().map_or(measured, |v| measured.at_node(w.win(), v.node()));
    Geometry { pane_area: placement.pane_area(&measured.insides()), ..measured }
}

/// Everything the scene needs besides the model.
#[derive(Clone)]
pub struct Look<'a> {
    pub(super) dressed: Option<super::dressed::AtNode<'a>>,
    /// The language the app is in, and what makes its messages into words.
    pub languages: &'a Languages,
    /// The theme.
    pub theme: &'a Theme,
    /// The terminal font size.
    pub mono_size: f32,
    /// The UI's base size (13 px by default).
    pub ui_size: f32,
    /// The terminal cell.
    pub cell: (f32, f32),
    /// Whose keys.
    pub platform: Platform,
    /// The window has the keyboard focus.
    pub focused: bool,
    /// What the pointer is over.
    pub hover: Option<Target>,
    /// The node of the window that is in.
    pub hover_in: Option<NodeId>,
    /// Where the pointer is, in the window (off it: `(-1, -1)`): which of
    /// two rows with one target it is over.
    pub pointer: (f32, f32),
    /// Every pane's shaped rows.
    pub terminals: &'a super::terminal::Terminals,
    /// The cursor is in the on half of its blink (always, when it doesn't blink).
    pub blink_on: bool,
    /// A tab or a group being dragged in the strip.
    pub dragging: Option<StripDrag>,
    /// The settings form's values, for the settings tab.
    pub form: Option<super::form::Form<'a>>,
    /// A group being renamed, a pin being dragged.
    pub files: super::files::Editing<'a>,
    /// The viewer's find field, while it's open.
    pub find: Option<super::viewer::FindField<'a>>,
    /// The link marked under the pointer.
    pub link: Option<&'a crate::model::link::Link>,
}

/// `top` over `below`, both straight alpha: what CSS draws for a
/// translucent border over its box's own background.
pub(super) fn over(top: Rgba, below: Rgba) -> Rgba {
    let a = top.a as f32 / 255.0;
    let mix = |t: u8, b: u8| (t as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    Rgba { r: mix(top.r, below.r), g: mix(top.g, below.g), b: mix(top.b, below.b), a: below.a.max(top.a) }
}

#[cfg(test)]
pub(in crate::ui) mod tests;
