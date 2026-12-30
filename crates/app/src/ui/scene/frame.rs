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
use crate::model::blocks::{Block, Side};
use crate::model::layout::{PaneId, Rect};
use crate::model::layouts::window::WindowKind;
use crate::model::sidebar::ListRows;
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
    pub(in crate::ui) pane_draws: &'a crate::model::blocks::Draws,
    rows: &'a ListRows<'a>,
    rects: &'a [(PaneId, Rect)],
    views: &'a crate::model::placement::Views,
}

/// Build the frame for `w`.
pub fn build(w: &Workspace, look: &Look, fonts: &mut Fonts) -> Scene {
    let kind = w.win().layout.shown.as_ref().map(|layout| layout.window.kind).unwrap_or_default();
    build_at_scale(w, look, fonts, 1., Drawing { kind, resize: true })
}

pub(in crate::ui) struct Drawing {
    pub kind: WindowKind,
    pub resize: bool,
}

pub(in crate::ui) fn build_at_scale(
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    device_scale: f32,
    drawing: Drawing,
) -> Scene {
    let set = look.dressed.and_then(|at| at.window.root_set());
    let _guard = set.map(|set| fonts.enter(set.id));
    let ui = &look.theme.ui;
    let clear = look.theme.chrome.as_ref().map_or(ui.window, |c| c.desk);
    let (rows, placement) = (ListRows::of(w), w.placement());
    let places = Arc::new(rows.places());
    let mut s = Scene {
        window_id: Some(w.layout.current()),
        device_scale,
        kind: drawing.kind,
        size: w.win().window,
        clear,
        places: places.clone(),
        keyboard: placement.keyboard(),
        ..Scene::default()
    };
    let g = w.win().geometry.unwrap_or_else(|| geometry(w, look.theme, look.cell));
    s.items.active = look.dressed.and_then(|at| at.window.active.as_ref().map(|(active, _)| active.clone()));
    let protected = look.protected_theme(&s);
    let scoped = protected.as_ref().map(|theme| Look { theme, ..look.clone() });
    let look = scoped.as_ref().unwrap_or(look);
    s.clear = s.clear_color();
    s.window_background(look);
    crate::ui::window_edges::movement(&mut s, w);
    let rects = w.pane_rects();
    let frame =
        Frame { pane_draws: &Default::default(), w, look, g: &g, rows: &rows, rects: &rects, views: placement.views() };
    let layers = layers(&places);
    for (at, layer) in layers.iter().enumerate() {
        blocks_in_layer(&mut s, fonts, &frame, layer);
        // What is held is over every block but an extension beside it.
        if at + 1 == layers.len() {
            lifted_pane(&mut s, w, look, fonts, &rects);
            lifted_tab_out(&mut s, w, look, fonts);
        }
        s.extension_layer(layer, &frame, fonts);
    }
    s.finish_access();
    super::super::panel::warning(&mut s, look, fonts, w.win().message.as_ref());
    over_panes(&mut s, fonts, &frame, &rects);
    super::super::panel::extensions::enlarged(&mut s, &w.win().panel, look, fonts);
    if let Some(card) = &w.win().layout_card {
        super::super::layout_card::draw(&mut s, card, &look.person_look(), fonts);
    } else if let Some(line) = &w.win().layout_notice {
        super::super::layout_card::notice(&mut s, line, &look.person_look(), fonts);
    }
    dialogs(&mut s, w, look, fonts);
    super::super::tooltip::draw(&mut s, w, look, fonts);
    if drawing.resize && s.layout_overlay.is_none() {
        super::super::window_edges::add(&mut s, look.platform, drawing.kind.bar);
    }
    s
}

/// The blocks of one layer: over those of the layers before, and an extension
/// over them all.
fn blocks_in_layer(s: &mut Scene, fonts: &mut Fonts, f: &Frame, layer: &Layer) {
    let (w, look) = (f.w, f.look);
    super::super::window_edges::moving_areas(s, &layer.nodes);
    chrome::lists(s, f.rows, look, fonts, layer);
    if let Some((node, _)) = layer.open(Block::Tabs) {
        chrome::in_strip_look(&look.in_node(&node.id), |strip_look| tab_strip(s, w, strip_look, fonts));
    }
    draw_panes(s, fonts, f, layer);
    if let Some((node, _)) = layer.open(Block::Chat) {
        super::super::chat::draw(s, w, &look.in_node(&node.id), fonts);
    }
    if let Some((node, _)) = layer.open(Block::Shells) {
        super::super::shells::draw(s, w, &look.in_node(&node.id), fonts);
    }
    edges(s, layer);
}

/// Each group draws its tab at its own size, including a second copy.
fn draw_panes(s: &mut Scene, fonts: &mut Fonts, f: &Frame, layer: &Layer) {
    for node in &layer.nodes {
        let Some(spot) = node.open() else { continue };
        if !matches!(node.block, Some(Block::Terminal | Block::Panes)) {
            continue;
        }
        let own = f.look.dressed.map(|_| {
            let mut own = f.look.in_node(&node.id);
            own.form = f.look.form.clone();
            own.find = f.look.find;
            own
        });
        let g = f.g.at_node(f.w.win(), &node.id);
        let f = &Frame { pane_draws: &node.draws, g: &g, look: own.as_deref().unwrap_or(f.look), ..*f };
        s.pane_start = s.items.len();
        match node.block {
            Some(Block::Terminal) => {
                if let Some((id, view)) = f.views.blocks.iter().find(|(_, v)| v.node() == &node.id) {
                    pane(s, fonts, f, *id, Place { rect: view.area(), focused: s.keyboard == Some(*id) });
                } else {
                    super::pane_card::empty_terminal(s, f.look, fonts, node, spot.content);
                }
            }
            Some(Block::Panes) => {
                let Some(id) = f.w.tab_shown_by(&node.id) else {
                    empty(s, f, fonts, node, spot.content);
                    continue;
                };
                let Some(tab) = f.w.layout.tab(id) else { continue };
                let mut views = f.views.groups();
                if let Some(view) = views.find(|v| v.node() == &node.id) {
                    draw_tab(s, fonts, f, view, tab);
                }
            }
            _ => {}
        }
    }
}

fn draw_tab(
    s: &mut Scene,
    fonts: &mut Fonts,
    f: &Frame,
    view: &crate::model::placement::PanesView,
    tab: &crate::model::layout::Tab,
) {
    let active = f.views.tab.as_ref().is_some_and(|v| v.node() == view.node());
    let (area, zoom) = if f.w.several_groups() {
        for (id, rect) in f.w.rects_in_group(view) {
            pane(s, fonts, f, id, Place { rect, focused: active && s.keyboard == Some(id) });
        }
        (view.area(), f.w.zoom_in_group(view, tab))
    } else {
        let Some(area) = f.g.pane_area else { return };
        for &(id, rect) in f.rects.iter().filter(|(p, _)| !f.views.blocks.iter().any(|(b, _)| b == p)) {
            pane(s, fonts, f, id, Place { rect, focused: s.keyboard == Some(id) });
        }
        (area, f.w.zoomed_pane())
    };
    if zoom.is_none() {
        for d in tab.root.dividers(area, f.g.gap) {
            s.unnamed_area(d.rect, Target::Divider(d.path, d.axis));
        }
    }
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

/// The pane `id` at `place`: a terminal's card, or the tab it is.
fn pane(s: &mut Scene, fonts: &mut Fonts, f: &Frame, id: PaneId, place: Place) {
    let (w, look, Place { rect, focused }) = (f.w, f.look, place);
    if let Some(shown) = w.panes.get(&id) {
        let pane = shown.seen_in(id, f.g.cells(rect));
        pane_card(s, fonts, f, &pane, place);
    } else if w.settings_tab == Some(id)
        && let Some(form) = &look.form
    {
        super::super::form::draw(s, w, form, look, fonts, rect, focused);
    } else if w.is_agents_view(id) {
        s.agents = Some(super::super::agents_view::draw(s, w, look, fonts, rect, focused));
    } else if let Some(v) = w.viewers.get(&id) {
        let file = super::super::viewer::FilePane { pane: id, viewer: v, rect, focused };
        super::super::viewer::draw(s, fonts, f, file);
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
    super::super::layout_editor::draw_overlay(&mut Canvas { s, look: &look.person_look(), fonts }, w);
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
        s.person_card_lost = !super::super::person_card::draw(s, w, open, &look.person_look(), fonts);
        s.cursor = None;
    }
    // The floating quick start guide, hidden whenever a modal dialog is open.
    if let Some(guide) = &w.win().quick_start
        && !modal_dialog_open(s, w)
    {
        super::super::quick_start::draw(s, w, guide, look, fonts);
    }
}

/// Whether a modal dialog covers the window (suppressing the floating quick start).
fn modal_dialog_open(s: &Scene, w: &Workspace) -> bool {
    let win = w.win();
    s.layout_overlay.is_some()
        || win.panel.visible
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
        super::super::connect::draw(s, w, &look.person_look(), fonts);
        s.cursor = None;
    }
    if let Some(share) = &w.win().share {
        super::super::share::draw(s, w, share, &look.person_look(), fonts);
        s.cursor = None;
    }
    if let Some(card) = &w.win().ssh_card {
        super::super::sshcard::draw(s, w, card, &look.person_look(), fonts);
        s.cursor = None;
    }
    if let Some(picker) = &w.win().agent_picker {
        super::super::agent_picker::draw(s, w, picker, look, fonts);
        s.cursor = None;
    }
    if w.machine_settings.relay_warning.is_some() {
        super::super::machines::relay_warning::draw(s, w, &look.person_look(), fonts);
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
    if modal_dialog_open(s, f.w) {
        s.quick_actions = None;
        return;
    }
    let drag = f.look.form.as_ref().and_then(|form| form.quick_drag);
    let mut canvas = super::super::canvas::Canvas { s, look: f.look, fonts };
    super::super::quick_actions_settings::draw_over_panes(&mut canvas, f.w, drag);
}
