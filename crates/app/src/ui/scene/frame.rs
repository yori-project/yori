//! Building one frame from the model: the sidebar and the tab strip, each
//! pane's card or tab, the side panels, then what goes over the panes (a
//! question, the menus, the branch switcher) and the dialogs over
//! everything. Its own module as the order a frame is drawn in.

use super::lifted::{lifted_pane, lifted_tab_out};
use super::pane_card::{Place, empty, pane_card};
use super::pane_overlays::prompt_card;
use super::tab_strip::tab_strip;
use super::{Look, Scene, Target, geometry};
use crate::model::blocks::{Block, Side, Spot};
use crate::model::layout::{PaneId, Rect};
use crate::model::sidebar_top;
use crate::model::workspace::{Geometry, Prompt, Workspace};
use crate::ui::chrome;
use crate::ui::text::Fonts;

/// How far each side of the sidebar's edge it is held.
const EDGE_REACH: f32 = 3.0;

/// A frame being built: the model, how it looks, and where everything
/// goes.
pub(in crate::ui) struct Frame<'a> {
    pub(in crate::ui) w: &'a Workspace,
    pub(in crate::ui) look: &'a Look<'a>,
    pub(in crate::ui) g: &'a Geometry,
}

/// Build the frame for `w`.
pub fn build(w: &Workspace, look: &Look, fonts: &mut Fonts) -> Scene {
    let ui = &look.theme.ui;
    let clear = look.theme.chrome.as_ref().map_or(ui.window, |c| c.desk);
    let mut s = Scene { size: w.win().window, clear, places: w.places(), ..Scene::default() };
    let g = match w.win().geometry {
        Some(g) => g,
        None => geometry(w, look.theme, look.cell),
    };
    moves_by_its_top(&mut s, w);
    let rects = w.pane_rects();
    let frame = Frame { w, look, g: &g };
    let last = s.places.drawn.iter().map(|place| place.layer).max().unwrap_or(0);
    for layer in 0..=last {
        blocks_in_layer(&mut s, fonts, &frame, &rects, layer);
        // What is held is over every block but an extension beside it.
        if layer == last {
            lifted_pane(&mut s, w, look, fonts, &rects);
            lifted_tab_out(&mut s, w, look, fonts);
        }
        if let Some(extension) = in_layer(&s, Block::Extension, layer) {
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

/// Where the first `block` shown is, if that is in `layer`.
fn in_layer(s: &Scene, block: Block, layer: u16) -> Option<Spot> {
    s.places.open(block).next().filter(|(place, _)| place.layer == layer).map(|(_, spot)| spot)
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
fn blocks_in_layer(s: &mut Scene, fonts: &mut Fonts, f: &Frame, rects: &[(PaneId, Rect)], layer: u16) {
    let (w, look) = (f.w, f.look);
    chrome::lists(s, w, look, fonts, layer);
    if in_layer(s, Block::Tabs, layer).is_some() {
        chrome::in_strip_look(look, |strip_look| tab_strip(s, w, strip_look, fonts));
    }
    let panes = in_layer(s, Block::Panes, layer).is_some();
    if let Some(area) = f.g.pane_area.filter(|_| panes && rects.is_empty()) {
        empty(s, w, look, fonts, area);
    }
    for (id, rect) in rects.iter().filter(|_| panes) {
        let place = Place { rect: *rect, focused: w.keyboard_pane() == Some(*id) };
        pane(s, fonts, f, *id, place);
    }
    if in_layer(s, Block::Chat, layer).is_some() {
        super::super::chat::draw(s, w, look, fonts);
    }
    if in_layer(s, Block::Shells, layer).is_some() {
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
fn edges(s: &mut Scene, layer: u16) {
    let places = s.places.clone();
    for place in places.drawn.iter().filter(|place| place.layer == layer) {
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
    if let Some(pane) = w.panes.get(&id) {
        pane_card(s, fonts, f, pane, place);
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

/// What goes over the panes: a question asked from the sidebar or a
/// non-terminal view, the new-tab menu, a drop-down list, the pane menu
/// or the git menu, the branch switcher, and a person card or "+N"'s list.
fn over_panes(s: &mut Scene, fonts: &mut Fonts, f: &Frame, rects: &[(PaneId, Rect)]) {
    let (w, look) = (f.w, f.look);
    if let Some((prompt, area)) = prompt_place(w, f.g, rects) {
        prompt_card(s, look, fonts, area, prompt);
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

/// The open question and where it is drawn: over the panes when asked
/// from the sidebar, at the foot of the view it was asked in; none here
/// for a terminal's, which its card draws.
fn prompt_place<'a>(w: &'a Workspace, g: &Geometry, rects: &[(PaneId, Rect)]) -> Option<(&'a Prompt, Rect)> {
    let prompt = w.win().prompt.as_ref()?;
    let area = match prompt.pane {
        None => g.pane_area.unwrap_or(middle(w.win().window)),
        Some(p) if g.pane_area.is_none() && w.layout.tab_of(p).is_some() => middle(w.win().window),
        Some(p) if w.panes.contains_key(&p) => return None,
        Some(p) => rects.iter().find(|(id, _)| *id == p)?.1,
    };
    Some((prompt, area))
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
