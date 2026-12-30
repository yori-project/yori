//! The pane bar's optional order. Fit only requested pieces, then place
//! their existing painters and hit areas in the measured slots.
use super::*;
use crate::model::blocks::LayoutPiece as Part;
use crate::ui::{bar_row, canvas::Canvas};

pub(super) struct Plan<'a> {
    pub pieces: &'a [Part],
    pub order: &'a [Part],
    pub widths: Widths,
    pub driver: f32,
}

pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, pane: &Pane, mut plan: Plan) -> Vec<Piece> {
    if d.at.h < actions::TRACK_HEIGHT {
        return Vec::new();
    }
    let row = d.at.inset(0., PAD.1, 0., PAD.0);
    let pieces = plan.pieces;
    let fixed = |piece| fixed_width(d, piece, plan.driver);
    plan.widths.fixed = pieces.iter().copied().map(fixed).sum();
    if !pieces.contains(&Part::Title) {
        plan.widths.title = 0.;
        plan.widths.note = 0.;
    }
    plan.widths.pieces.retain(|(p, _)| pieces.iter().any(|part| part.drops().contains(p)));
    let fit = fit(&plan.widths, row.w, plan.order);
    let d = &Drawing { shown: &fit.shown, ..*d };
    let measure = |part| match part {
        Part::Title => GAP + fit.text.min(plan.widths.title + plan.widths.note),
        _ if part.droppable() => plan
            .widths
            .pieces
            .iter()
            .find(|(p, _)| part.drops().contains(p) && d.shows(*p))
            .map_or(0., |(_, width)| *width),
        _ => fixed(part),
    };
    let mut canvas = Canvas { s, fonts, look: d.look };
    for (piece, slot) in bar_row::slots(row, pieces, measure) {
        paint(&mut canvas, d, pane, piece, slot);
    }
    fit.dropped
}

pub(super) fn fit(widths: &Widths, room: f32, order: &[Part]) -> panebar::Fit {
    let drops: Vec<_> = order.iter().flat_map(|part| part.drops()).copied().collect();
    panebar::fit_in_order(widths, room, &drops)
}

fn fixed_width(d: &Drawing, part: Part, driver: f32) -> f32 {
    match part {
        Part::Icon => PROGRAM + GAP,
        Part::State => DOT + DOT_GAP,
        Part::Title => GAP,
        Part::Driver => driver,
        Part::Close => actions::BUTTON,
        Part::Chat => d.chat.map_or(0., |(_, width)| width),
        Part::Shells => d.shells.map_or(0., |(_, width)| width),
        _ => bar_row::width(part),
    }
}

fn paint(c: &mut Canvas, d: &Drawing, pane: &Pane, part: Part, at: Rect) {
    let right = at.right() - GAP;
    match part {
        Part::Icon => icon_chip(c.s, c.fonts, d, at.x),
        Part::State => c.s.dot(at.x + DOT / 2., d.mid(), DOT, state_dot(d, pane)),
        Part::Title => {
            title_words(c.s, c.fonts, d, at.x, at.w - GAP);
        }
        Part::Driver => people::driver_in(c.s, c.fonts, d, right, at.x),
        Part::Members => {
            people::members(c.s, c.fonts, d, right);
        }
        Part::Bell | Part::Cropped => {
            marks(c.s, c.fonts, &Drawing { shown: part.drops(), ..*d }, right);
        }
        Part::Logo | Part::Collapse | Part::WindowButtons => bar_row::draw(c, part, at, Target::ToggleSidebar),
        _ => paint_chip(c, d, part, at),
    }
}

fn paint_chip(c: &mut Canvas, d: &Drawing, part: Part, at: Rect) {
    match part {
        Part::Folder => {
            folder(c.s, c.fonts, d, at.x);
        }
        Part::Branch => {
            branch(c.s, c.fonts, d, at.x);
        }
        Part::Diff => {
            diff(c.s, c.fonts, d, at.x);
        }
        Part::Ports => {
            ports::draw(c.s, c.fonts, d, at.x);
        }
        _ => actions::draw_one(c.s, c.fonts, d, part, at),
    };
}
