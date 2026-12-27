//! A corner of the app at its real size, with the surface being set up as it
//! will be and the rest dimmed; its buttons select their entries.

mod buttons;
mod cards;
mod sidebar;
mod window;

use super::controls::{clipped, faded};
use super::{Hit, Page, hit_of};
use crate::model::layout::Rect;
use crate::model::quick_actions::{QuickActions, Surface};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::canvas::Canvas;
pub(super) use cards::open_card;

/// The stage, but for the `+` menu, which needs its own height.
const STAGE: f32 = 164.0;
/// Between the stage's edge and the window in it, and between its cards.
const INSET: f32 = 10.0;
/// The sidebar, and while one of its rows is what is set up.
const SIDEBAR: (f32, f32) = (150.0, 232.0);
/// How much of the rest of the window's colours is left.
const DIMMED: f32 = 0.5;
/// How far up the stage's foot fades.
const FADE: f32 = 44.0;

/// A card the picture opens while the pointer is over its button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Card {
    /// A group's actions.
    Group(String),
    /// The actions there is no room for.
    More,
}

/// What the picture shows.
#[derive(Clone, Copy)]
struct Shot<'a> {
    w: &'a Workspace,
    /// The quick actions as they will be.
    all: &'a QuickActions,
    surface: Surface,
}

impl Shot<'_> {
    /// Whether a drag is what they will be by: the picture then answers to
    /// nothing.
    fn dims(self, surface: Surface) -> f32 {
        if self.surface == surface { 1.0 } else { DIMMED }
    }
}

/// Draw the picture over `at`'s top: where it ends.
pub(super) fn draw(c: &mut Canvas, page: Page, at: Rect) -> f32 {
    let surface = page.w.quick_actions.surface;
    let all = page.drag.map_or_else(|| page.w.quick_actions_with_draft(), |d| d.foreseen(page.w));
    let shot = Shot { w: page.w, all: &all, surface };
    // Its height is that of what is there, so nothing moves under a drag.
    let height = if surface == Surface::NewTabMenu { cards::plus_height(page.w) + 60.0 } else { STAGE };
    let covers = c.s.quick_actions.as_ref().is_some_and(|d| d.covers);
    let width = if covers && surface.is_row() { at.w.min(280.0) } else { at.w };
    let stage = Rect { w: width, h: height, ..at };
    let desk = desk(c);
    c.s.rect(stage, desk, 14.0);
    let inner = stage.inset(INSET, INSET, 0.0, INSET);
    let hits_from = c.s.hits.len();
    clipped(c, stage, |c| {
        let sidebar = if surface.is_row() { SIDEBAR.1 } else { SIDEBAR.0 };
        match (covers, surface.is_row()) {
            (true, true) => sidebar::draw(c, shot, inner),
            (true, false) => window::draw(c, shot, inner),
            (false, _) => {
                sidebar::draw(c, shot, Rect { w: sidebar, ..inner });
                window::draw(c, shot, inner.inset(0.0, 0.0, 0.0, sidebar + INSET));
            }
        }
        fade_out(c, stage, desk);
        if surface == Surface::NewTabMenu {
            cards::plus_menu(c, shot, inner.x + if covers { 0.0 } else { sidebar + INSET }, inner.y + window::STRIP);
        }
    });
    if page.drag.is_some() {
        c.s.hits.truncate(hits_from);
    }
    stage.bottom()
}

/// The window's own colour, behind its cards.
fn desk(c: &Canvas) -> Rgba {
    c.look.theme.chrome.as_ref().map_or(c.ui().field, |chrome| chrome.desk)
}

/// The stage's foot goes over into the desk: the window goes on under it.
fn fade_out(c: &mut Canvas, stage: Rect, desk: Rgba) {
    const STEPS: usize = 22;
    let step = FADE / STEPS as f32;
    for i in 0..STEPS {
        let strip = Rect::new(
            stage.x + INSET - 1.0,
            stage.bottom() - FADE + i as f32 * step,
            stage.w - 2.0 * INSET + 2.0,
            step,
        );
        c.s.rect(strip, desk.with_alpha((i + 1) as f32 / STEPS as f32), 0.0);
    }
}

/// The card the pointer has open: it is over its button, or in it.
fn pointed_card(c: &Canvas) -> Option<Card> {
    match c.look.hover.as_ref().and_then(hit_of)? {
        Hit::PreviewOpens(card) | Hit::PreviewCard(card) | Hit::PreviewItem(card, _) => Some(card.clone()),
        _ => None,
    }
}

/// `draw`, dimmed unless `shot` is of `surface`.
fn of_surface(c: &mut Canvas, shot: Shot, surface: Surface, draw: impl FnOnce(&mut Canvas)) {
    faded(c, shot.dims(surface), draw);
}
