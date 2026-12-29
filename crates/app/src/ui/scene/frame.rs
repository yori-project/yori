//! Building one frame from the model: the sidebar and the tab strip, each
//! pane's card or tab, the side panels, then what goes over the panes (a
//! question, the menus, the branch switcher) and the dialogs over
//! everything. Its own module as the order a frame is drawn in.

use super::driver_card::{self, Ask, called};
use super::layers::{Layer, layers};
use super::lifted::{lifted_pane, lifted_tab_out};
use super::pane_card::{Place, empty, pane_card};
use super::pane_overlays::prompt_card;
use super::tab_strip::tab_strip;
use super::{Look, Scene, Target, geometry};
use crate::model::blocks::{Block, Side, Spot};
use crate::model::layout::{PaneId, Rect};
use crate::model::sidebar::ListRows;
use crate::model::sidebar_top;
use crate::model::workspace::{Geometry, Workspace};
use crate::ui::canvas::Canvas;
use crate::ui::chrome;
use crate::ui::text::Fonts;
use std::sync::Arc;

/// How far each side of the sidebar's edge it is held.
const EDGE_REACH: f32 = 3.0;

/// The room for the driver's card of a pane it has no room over.
const UNSEEN_ASK: f32 = 296.0;

/// A frame being built: the model, how it looks, and where everything
/// goes.
pub(in crate::ui) struct Frame<'a> {
    pub(in crate::ui) w: &'a Workspace,
    pub(in crate::ui) look: &'a Look<'a>,
    pub(in crate::ui) g: &'a Geometry,
    rows: &'a ListRows<'a>,
    views: &'a crate::model::placement::Views,
}

/// Build the frame for `w`.
pub fn build(w: &Workspace, look: &Look, fonts: &mut Fonts) -> Scene {
    let ui = &look.theme.ui;
    let clear = look.theme.chrome.as_ref().map_or(ui.window, |c| c.desk);
    let (rows, placement) = (ListRows::of(w), w.placement());
    let places = Arc::new(rows.places());
    let keyboard = placement.keyboard();
    let mut s = Scene { size: w.win().window, clear, places: places.clone(), keyboard, ..Scene::default() };
    let g = match w.win().geometry {
        Some(g) => g,
        None => geometry(w, look.theme, look.cell),
    };
    moves_by_its_top(&mut s, w);
    let rects = w.pane_rects();
    let frame = Frame { w, look, g: &g, rows: &rows, views: placement.views() };
    let layers = layers(&places);
    for (at, layer) in layers.iter().enumerate() {
        blocks_in_layer(&mut s, fonts, &frame, &rects, layer);
        // What is held is over every block but an extension beside it.
        if at + 1 == layers.len() {
            lifted_pane(&mut s, w, look, fonts, &rects);
            lifted_tab_out(&mut s, w, look, fonts);
        }
        if let Some(extension) = layer.spot(Block::Extension) {
            let card = in_the_window(extension, chrome::look_numbers(look.theme).inset);
            super::super::panel::draw(&mut s, &w.win().panel, card, look, fonts);
        }
    }
    super::super::panel::warning(&mut s, look, fonts, w.win().message.as_ref());
    over_panes(&mut s, fonts, &frame, &rects);
    super::super::panel::extensions::enlarged(&mut s, &w.win().panel, look, fonts);
    if let Some(card) = &w.win().layout_card {
        super::super::layout_card::draw(&mut s, card, look, fonts);
    }
    dialogs(&mut s, w, look, fonts);
    super::super::tooltip::draw(&mut s, w, look, fonts);
    s
}

/// A card whose part of the window ends before it does, back in the window,
/// `inset` from its side.
fn in_the_window(spot: Spot, inset: f32) -> Rect {
    let end = spot.slot.right();
    if spot.content.x + spot.content.w <= end {
        return spot.content;
    }
    let w = spot.content.w.min(end - inset).max(0.0);
    Rect { x: end - inset - w, w, ..spot.content }
}

/// The blocks of one layer: over those of the layers before, and an extension
/// over them all.
fn blocks_in_layer(s: &mut Scene, fonts: &mut Fonts, f: &Frame, rects: &[(PaneId, Rect)], layer: &Layer) {
    let (w, look) = (f.w, f.look);
    chrome::lists(s, f.rows, look, fonts, layer);
    if layer.spot(Block::Tabs).is_some() {
        chrome::in_strip_look(look, |strip_look| tab_strip(s, w, strip_look, fonts));
    }
    let panes = layer.spot(Block::Panes).is_some();
    if let Some(area) = f.g.pane_area.filter(|_| panes && w.layout.active().is_none()) {
        empty(s, w, look, fonts, area);
    }
    let blocks = &f.views.blocks;
    for node in layer.nodes.iter().filter(|node| node.block == Some(Block::Terminal)) {
        let Some(spot) = node.open() else { continue };
        if !blocks.iter().any(|(_, view)| view.node() == &node.id) {
            super::pane_card::empty_terminal(s, look, fonts, node, spot.content);
        }
    }
    let here = |id| match blocks.iter().find(|(p, _)| *p == id) {
        Some((_, view)) => layer.nodes.iter().any(|node| &node.id == view.node()),
        None => panes,
    };
    for (id, rect) in rects.iter().filter(|(id, _)| here(*id)) {
        let place = Place { rect: *rect, focused: s.keyboard == Some(*id) };
        pane(s, fonts, f, *id, place);
    }
    if layer.spot(Block::Chat).is_some() {
        super::super::chat::draw(s, w, look, fonts);
    }
    if layer.spot(Block::Shells).is_some() {
        super::super::shells::draw(s, w, look, fonts);
    }
    // A zoomed pane has no dividers beside it.
    let tab = w.layout.active().filter(|_| panes && w.zoomed_pane().is_none());
    if let (Some(area), Some(tab)) = (f.g.pane_area, tab) {
        for d in tab.root.dividers(area, f.g.gap) {
            s.unnamed_area(d.rect, Target::Divider(d.path, d.axis));
        }
    }
    edges(s, layer);
}

/// The sides of `layer`'s nodes that are dragged to size them. Each crosses
/// into the slot beside it, so it is easy to hold.
fn edges(s: &mut Scene, layer: &Layer) {
    for place in &layer.nodes {
        let Some((side, slot)) = place.edge() else { continue };
        let (at, across) = match side {
            Side::Left => (slot.x, true),
            Side::Right => (slot.right(), true),
            Side::Top => (slot.y, false),
            Side::Bottom => (slot.bottom(), false),
        };
        let held = match across {
            true => Rect { x: at - EDGE_REACH, w: 2.0 * EDGE_REACH, ..slot },
            false => Rect { y: at - EDGE_REACH, h: 2.0 * EDGE_REACH, ..slot },
        };
        s.unnamed_area(held, Target::Edge { node: place.id.clone(), across });
    }
}

/// Beside macOS's window buttons the window is moved, where its layout has no
/// column with a head to do it: under every block.
fn moves_by_its_top(s: &mut Scene, w: &Workspace) {
    let Some(room) = sidebar_top::buttons_room(w.win()) else { return };
    if s.places.drawn.iter().all(|place| place.draws.head.is_empty()) {
        s.unnamed_area(Rect { w: s.size.0, ..room }, Target::MoveWindow);
    }
}

/// The pane `id` at `place`: a terminal's card, or the tab it is.
fn pane(s: &mut Scene, fonts: &mut Fonts, f: &Frame, id: PaneId, place: Place) {
    let (w, look, Place { rect, focused }) = (f.w, f.look, place);
    if let Some(pane) = w.seen_pane(id) {
        pane_card(s, fonts, f, &pane, place);
    } else if w.settings_tab == Some(id)
        && let Some(form) = &look.form
    {
        super::super::form::draw(s, w, form, look, fonts, rect, focused);
    } else if w.is_agents_view(id) {
        s.agents = Some(super::super::agents_view::draw(s, w, look, fonts, rect, focused));
    } else if let Some(v) = w.viewers.get(&id) {
        let find = look.find.as_ref().filter(|_| focused);
        super::super::viewer::draw(s, w, look, fonts, f.g, id, v, rect, focused, find);
    } else if w.changes.contains_key(&id) {
        super::super::changes::draw(s, w, look, fonts, id, rect, focused);
    } else if w.history.contains_key(&id) {
        super::super::history::draw(s, w, look, fonts, id, rect, focused);
    } else if w.worktrees.views.contains_key(&id) {
        super::super::worktrees::draw(s, w, look, fonts, super::super::worktrees::Place { pane: id, rect, focused });
    } else if w.browsers.contains(id) {
        let mut canvas = super::super::canvas::Canvas { s, look, fonts };
        super::super::browser::draw(&mut canvas, w, id, rect, focused);
    }
}

/// What goes over the panes, and over every float: who asks to drive one, the
/// open question, the new-tab menu, a drop-down list, the pane menu
/// or the git menu, the branch switcher, and a person card or "+N"'s list.
fn over_panes(s: &mut Scene, fonts: &mut Fonts, f: &Frame, rects: &[(PaneId, Rect)]) {
    let (w, look) = (f.w, f.look);
    asks(s, fonts, f);
    if let Some(prompt) = &w.win().prompt {
        prompt_card(s, look, fonts, prompt_place(w, prompt.pane), prompt);
    }
    // The new-tab menu under the strip's `+`.
    if let Some(menu) = &w.win().new_tab_menu {
        super::super::newtab::draw(s, w, menu, look, fonts);
    }
    // A sidebar row's `···` overflow popover.
    if let Some(menu) = &w.win().quick_more {
        super::super::quick_actions::draw_more_menu(s, w, menu, look, fonts);
    }
    // A quick action group's vertical dropdown.
    if let Some(menu) = &w.win().quick_group {
        super::super::quick_actions_group::draw_group_menu(s, w, menu, look, fonts);
    }
    over_quick_actions(s, fonts, f);
    // A drop-down list, under its row's button.
    if let Some(list) = &w.win().dropdown {
        super::super::dropdown::draw(s, w, list, look, fonts);
    }
    // The pane menu, at the pointer that opened it, or
    // the git menu or its picker over its changes view.
    super::super::gitmenu::menus_over_panes(s, w, look, fonts);
    // The branch switcher, under the branch it was opened from.
    if let Some(sw) = &w.win().switcher {
        let anchor = switcher_anchor(s, f, rects, sw.pane);
        super::super::changes::switcher(s, sw, look, fonts, anchor);
        s.cursor = None;
    }
    // A person card, or "+N"'s list, at the avatar it was opened from;
    // closed (`App::build`) once that isn't drawn.
    if let Some(open) = &w.win().person_card {
        s.person_card_lost = !super::super::person_card::draw(s, w, open, look, fonts);
        s.cursor = None;
    }
    // The floating quick start guide, hidden whenever a modal dialog is open.
    if let Some(guide) = &w.win().quick_start
        && !modal_dialog_open(w)
    {
        super::super::quick_start::draw(s, w, guide, look, fonts);
    }
}

/// Whether a modal dialog covers the window (suppressing the floating quick start).
fn modal_dialog_open(w: &Workspace) -> bool {
    let win = w.win();
    win.panel.visible
        || w.connect_here()
        || win.share.is_some()
        || win.ssh_card.is_some()
        || win.agent_picker.is_some()
        || w.machine_settings.relay_warning.is_some()
        || win.jump.is_some()
}

/// The driver's card of each pane someone asks to drive: over it, and the
/// first of those with no room for one in the middle of the window, where it
/// says which terminal it is about.
fn asks(s: &mut Scene, fonts: &mut Fonts, f: &Frame) {
    let mut canvas = Canvas { s, look: f.look, fonts };
    for pane in f.w.panes_asked_for().iter().filter_map(|id| f.w.seen_pane(*id)) {
        if let Some(over) = f.w.room_to_ask_in(pane.id) {
            driver_card::draw(&mut canvas, f.w, &Ask { pane: &pane, over, terminal: None });
        }
    }
    if let Some(pane) = f.w.asked_for_without_room().and_then(|id| f.w.seen_pane(id)) {
        let middle = middle(f.w.win().window);
        let w = middle.w.min(UNSEEN_ASK);
        let over = Rect { x: (middle.w - w) / 2.0, w, ..middle };
        driver_card::draw(&mut canvas, f.w, &Ask { pane: &pane, over, terminal: Some(called(f.w, &pane)) });
    }
}

/// Where a question is asked: over the pane it is about, over all of them if
/// it is about none, and in the middle of the window where it couldn't be read
/// there.
fn prompt_place(w: &Workspace, pane: Option<PaneId>) -> Rect {
    let room = pane.map_or_else(|| w.room_to_ask(), |pane| w.room_to_ask_in(pane));
    room.unwrap_or(middle(w.win().window))
}

/// Where the branch switcher of `pane` opens: under its branch's pill,
/// else at its pane's top, else at the pane area's.
fn switcher_anchor(s: &Scene, f: &Frame, rects: &[(PaneId, Rect)], pane: PaneId) -> Rect {
    s.hits
        .iter()
        .find(|h| matches!(&h.target, Target::Branch(p) | Target::Changes(p, crate::model::changes::Hit::Branch) if *p == pane))
        .map(|h| h.rect)
        .or_else(|| rects.iter().find(|(p, _)| *p == pane).map(|(_, r)| Rect::new(r.x + 10.0, r.y, 0.0, 24.0)))
        .unwrap_or_else(|| {
            let area = f.g.pane_area.unwrap_or(middle(s.size));
            Rect::new(area.x + 10.0, area.y, 0.0, 24.0)
        })
}

/// Where what belongs to no place on screen is asked: the middle of the
/// window.
fn middle((width, height): (f32, f32)) -> Rect {
    Rect::new(0.0, height / 4.0, width, height / 2.0)
}

/// The dialogs over everything, each taking every click and key while
/// it's open: Add a machine's card, the Share dialog, the SSH address
/// card, the warning that a machine's relay stays on, and Jump anywhere.
/// Nothing under them has the input method's place.
fn dialogs(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    if w.connect_here() {
        super::super::connect::draw(s, w, look, fonts);
        s.cursor = None;
    }
    if let Some(share) = &w.win().share {
        super::super::share::draw(s, w, share, look, fonts);
        s.cursor = None;
    }
    if let Some(card) = &w.win().ssh_card {
        super::super::sshcard::draw(s, w, card, look, fonts);
        s.cursor = None;
    }
    if let Some(picker) = &w.win().agent_picker {
        super::super::agent_picker::draw(s, w, picker, look, fonts);
        s.cursor = None;
    }
    if w.machine_settings.relay_warning.is_some() {
        super::super::machines::relay_warning::draw(s, w, look, fonts);
        s.cursor = None;
    }
    if w.win().handover.is_some() {
        super::super::handover::draw_banner(s, w, look, fonts);
    }
    if let Some(jump) = &w.win().jump {
        let does = super::super::jump::enter_does(jump, w);
        super::super::jump::draw(s, jump, does, look, fonts);
        s.cursor = None;
    }
}

/// What Settings → Quick actions has over its page.
fn over_quick_actions(s: &mut Scene, fonts: &mut Fonts, f: &Frame) {
    if modal_dialog_open(f.w) {
        s.quick_actions = None;
        return;
    }
    let drag = f.look.form.as_ref().and_then(|form| form.quick_drag);
    let mut canvas = super::super::canvas::Canvas { s, look: f.look, fonts };
    super::super::quick_actions_settings::draw_over_panes(&mut canvas, f.w, drag);
}
