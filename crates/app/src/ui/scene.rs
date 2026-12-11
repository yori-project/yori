//! What one frame draws, built from the model: the sidebar, tab strip and
//! pane cards, as a list of shapes and text in logical pixels, plus where
//! each clickable thing is. No GPU here, so layout is tested without a
//! window; `gpu` turns a scene into pixels, for the window and for `shot`.

mod icons;
mod item;
mod lifted;
mod pane_card;
mod pane_overlays;
mod strip_drag;
mod tab_strip;
mod target;

use super::chrome;
use super::text::{Face, Fonts};
use crate::model::keymap::Platform;
use crate::model::layout::{PaneId, Rect, TabId};
use crate::model::theme::{Rgba, Theme};
use crate::model::workspace::{Geometry, Prompt, Workspace};
pub(super) use icons::{cog, half_disc, magnifier, mark, note, rings, screen};
pub use item::Item;
use lifted::{lifted_pane, lifted_tab_out};
use pane_card::{empty, pane_card};
use pane_overlays::prompt_card;
pub use strip_drag::{StripDrag, StripDrop};
use tab_strip::tab_strip;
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
    pub label: String,
}

/// One frame.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    /// The window's logical size.
    pub size: (f32, f32),
    /// The background.
    pub clear: Rgba,
    /// What to draw, back to front.
    pub items: Vec<Item>,
    /// What can be clicked, later ones on top.
    pub hits: Vec<Hit>,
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
    /// Each session history tab drawn, and the furthest its list may
    /// scroll (the first row from which the rest fill it), when it was
    /// drawn.
    pub history_most: Vec<(PaneId, usize)>,
    /// How far the settings tab's Machines section really scrolled, held
    /// within what there is, when it was drawn.
    pub machines_scroll: Option<f32>,
    /// How far the settings tab's App section really scrolled, when it
    /// was drawn.
    pub app_settings: Option<super::form::AppScroll>,
    /// The settings tab's rows, as drawn (`state`'s `settings.rows`).
    pub settings_rows: Vec<super::form::RowDrawn>,
    /// Each machine's sidebar row, as drawn (`state`'s
    /// `sidebar.machines[].drawn`).
    pub machine_rows: Vec<super::sidebar::MachineRowDrawn>,
    /// What the Agents view drew, when it was.
    pub agents: Option<super::agents_view::Drawn>,
    /// The chat panel's list, when it was drawn: the
    /// furthest it scrolls, and how tall its view is.
    pub chat_most: Option<(f32, f32)>,
    /// The helper shells side panel's body, when drawn: `(max_scroll, viewport_h)`.
    pub shells_most: Option<(f32, f32)>,
    /// The window's person card wasn't drawn: what it was opened from
    /// isn't drawn now, so it closes.
    pub person_card_lost: bool,
}

impl Scene {
    /// The topmost thing at `(x, y)`.
    pub fn hit(&self, x: f32, y: f32) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(x, y))
    }

    pub(super) fn rect(&mut self, rect: Rect, fill: Rgba, radius: f32) {
        self.items.push(Item::Rect { rect, fill, border: Rgba::default(), border_width: 0.0, radius });
    }

    pub(super) fn boxed(&mut self, rect: Rect, fill: Rgba, border: Rgba, border_width: f32, radius: f32) {
        self.items.push(Item::Rect { rect, fill, border, border_width, radius });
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

    pub(super) fn hit_area(&mut self, rect: Rect, target: Target, label: impl Into<String>) {
        self.hits.push(Hit { rect, target, label: label.into() });
    }
}

/// Text placed in a box of `height` at `y`, centred on the face's height.
pub(super) fn baseline(fonts: &Fonts, face: Face, size: f32, y: f32, height: f32) -> f32 {
    let (ascent, descent) = fonts.metrics(face, size);
    (y + (height - (ascent + descent)) / 2.0 + ascent).round()
}

/// The look's sizes, in logical pixels.
pub mod size {
    /// Around the content area.
    pub const EDGE: f32 = 8.0;
    /// The tab strip's height.
    pub const TAB_STRIP: f32 = 30.0;
    /// Between the tab strip and the panes.
    pub const STRIP_TO_PANES: f32 = 6.0;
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
    let (width, height) = w.win().window;
    let sidebar = chrome::sidebar_extent(w, theme);
    let (left, edge) = chrome::content_offsets(theme);
    let content =
        Rect::new(sidebar + left, edge, (width - sidebar - left - edge).max(0.0), (height - 2.0 * edge).max(0.0));
    let (band, under) = chrome::strip_band(theme);
    let top = band + under;
    let area = Rect::new(content.x, content.y + top, content.w, (content.h - top).max(0.0));
    let (pane_area, chat) = super::chat::place(w, theme, area);
    let (pane_area, shells) = if chat.is_some() { (pane_area, None) } else { super::shells::place(w, theme, area) };
    Geometry {
        pane_area,
        chat,
        shells,
        cell_w: cell.0,
        cell_h: cell.1,
        gap: theme.pane.gap,
        border: size::BORDER,
        bar: theme.pane.bar_height + 1.0,
        pad_y: theme.pane.padding_y,
        pad_x: theme.pane.padding_x,
    }
}

/// Everything the scene needs besides the model.
pub struct Look<'a> {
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

/// Build the frame for `w`.
pub fn build(w: &Workspace, look: &Look, fonts: &mut Fonts) -> Scene {
    let ui = &look.theme.ui;
    let clear = look.theme.chrome.as_ref().map_or(ui.window, |c| c.desk);
    let mut s = Scene { size: w.win().window, clear, ..Scene::default() };
    let g = match w.win().geometry {
        Some(g) => g,
        None => geometry(w, look.theme, look.cell),
    };
    chrome::sidebar(&mut s, w, look, fonts);
    chrome::in_strip_look(look, |strip_look| tab_strip(&mut s, w, strip_look, fonts, &g));
    let rects = w.pane_rects();
    if rects.is_empty() {
        empty(&mut s, w, look, fonts, &g);
    }
    let focused = w.layout.focused();
    for (id, rect) in &rects {
        if let Some(pane) = w.panes.get(id) {
            pane_card(&mut s, w, look, fonts, &g, pane, *rect, focused == Some(*id));
        } else if w.settings_tab == Some(*id)
            && let Some(form) = &look.form
        {
            super::form::draw(&mut s, w, form, look, fonts, *rect, focused == Some(*id));
        } else if w.is_agents_view(*id) {
            s.agents = Some(super::agents_view::draw(&mut s, w, look, fonts, *rect, focused == Some(*id)));
        } else if let Some(v) = w.viewers.get(id) {
            let find = look.find.as_ref().filter(|_| focused == Some(*id));
            super::viewer::draw(&mut s, w, look, fonts, &g, *id, v, *rect, focused == Some(*id), find);
        } else if w.changes.contains_key(id) {
            super::changes::draw(&mut s, w, look, fonts, *id, *rect, focused == Some(*id));
        } else if w.history.contains_key(id) {
            super::history::draw(&mut s, w, look, fonts, *id, *rect, focused == Some(*id));
        } else if w.worktrees.views.contains_key(id) {
            let place = super::worktrees::Place { pane: *id, rect: *rect, focused: focused == Some(*id) };
            super::worktrees::draw(&mut s, w, look, fonts, place);
        }
    }
    // The chat panel or helper shells side panel beside the panes.
    super::chat::draw(&mut s, w, look, fonts);
    super::shells::draw(&mut s, w, look, fonts);
    // A zoomed pane has no dividers beside it.
    if let Some(tab) = w.layout.active().filter(|_| w.zoomed_pane().is_none()) {
        for d in tab.root.dividers(g.pane_area, g.gap) {
            s.hit_area(d.rect, Target::Divider(d.path, d.axis), "");
        }
    }
    let edge = chrome::sidebar_extent(w, look.theme);
    s.hit_area(Rect::new(edge - 3.0, 0.0, 6.0, w.win().window.1), Target::SidebarEdge, "");
    lifted_pane(&mut s, w, look, fonts, &rects);
    lifted_tab_out(&mut s, w, look, fonts);
    if let Some((prompt, area)) = prompt_place(w, &g, &rects) {
        prompt_card(&mut s, look, fonts, area, &prompt.text, &prompt.confirm);
    }
    // The new-tab menu under the strip's `+`.
    if let Some(menu) = &w.win().new_tab_menu {
        super::newtab::draw(&mut s, w, menu, look, fonts);
    }
    // A drop-down list, under its row's button.
    if let Some(list) = &w.win().dropdown {
        super::dropdown::draw(&mut s, w, list, look, fonts);
    }
    // The pane menu, at the pointer that opened it, or
    // the git menu or its picker over its changes view.
    super::gitmenu::menus_over_panes(&mut s, w, look, fonts);
    // The branch switcher, under the branch it was opened from.
    if let Some(sw) = &w.win().switcher {
        let anchor = s
            .hits
            .iter()
            .find(|h| matches!(&h.target, Target::Branch(p) | Target::Changes(p, crate::model::changes::Hit::Branch) if *p == sw.pane))
            .map(|h| h.rect)
            .or_else(|| rects.iter().find(|(p, _)| *p == sw.pane).map(|(_, r)| Rect::new(r.x + 10.0, r.y, 0.0, 24.0)))
            .unwrap_or(Rect::new(g.pane_area.x + 10.0, g.pane_area.y, 0.0, 24.0));
        super::changes::switcher(&mut s, sw, look, fonts, anchor);
        s.cursor = None;
    }
    // A person card, or "+N"'s list, at the avatar it was opened from;
    // closed (`App::build`) once that isn't drawn.
    if let Some(open) = &w.win().person_card {
        s.person_card_lost = !super::person_card::draw(&mut s, w, open, look, fonts);
        s.cursor = None;
    }
    // Add a machine's card over the window, taking every click and key
    // while it's open.
    if w.connect_here() {
        super::connect::draw(&mut s, w, look, fonts);
        s.cursor = None;
    }
    // The Share dialog over the window, taking every click and key while
    // it's open.
    if let Some(share) = &w.win().share {
        super::share::draw(&mut s, w, share, look, fonts);
        s.cursor = None;
    }
    // The SSH address card over everything, taking every click while it's
    // open.
    if let Some(card) = &w.win().ssh_card {
        super::sshcard::draw(&mut s, w, card, look, fonts);
        s.cursor = None;
    }
    // The warning that a machine's relay stays on.
    if w.machine_settings.relay_warning.is_some() {
        super::machines::relay_warning::draw(&mut s, w, look, fonts);
        s.cursor = None;
    }
    // Jump anywhere over everything, taking every click while it's open.
    if let Some(jump) = &w.win().jump {
        super::jump::draw(&mut s, jump, look, fonts);
        // Nothing under it has the input method's place.
        s.cursor = None;
    }
    super::tooltip::draw(&mut s, look, fonts);
    s
}

/// The open question and where it is drawn: over the panes when asked
/// from the sidebar, at the foot of the view it was asked in; none here
/// for a terminal's, which its card draws.
fn prompt_place<'a>(w: &'a Workspace, g: &Geometry, rects: &[(PaneId, Rect)]) -> Option<(&'a Prompt, Rect)> {
    let prompt = w.win().prompt.as_ref()?;
    let area = match prompt.pane {
        None => g.pane_area,
        Some(p) if w.panes.contains_key(&p) => return None,
        Some(p) => rects.iter().find(|(id, _)| *id == p)?.1,
    };
    Some((prompt, area))
}

/// `top` over `below`, both straight alpha: what CSS draws for a
/// translucent border over its box's own background.
pub(super) fn over(top: Rgba, below: Rgba) -> Rgba {
    let a = top.a as f32 / 255.0;
    let mix = |t: u8, b: u8| (t as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    Rgba { r: mix(top.r, below.r), g: mix(top.g, below.g), b: mix(top.b, below.b), a: below.a.max(top.a) }
}

#[cfg(test)]
mod tests;
