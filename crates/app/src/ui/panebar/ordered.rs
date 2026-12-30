//! The pane bar's optional order. Fit only requested pieces, then place
//! their existing painters and hit areas in the measured slots.
use super::*;
use crate::model::blocks::LayoutPiece as Part;
use crate::ui::{bar_row, canvas::Canvas};

pub(super) struct Plan<'a> {
    pub pieces: &'a [Part],
    pub order: &'a [Part],
    pub widths: Widths,
    pub driver: people::DriverWidths,
}

pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, pane: &Pane, mut plan: Plan) -> Vec<Piece> {
    if d.at.h < actions::TRACK_HEIGHT {
        return Vec::new();
    }
    let row = d.at.inset(0., PAD.1, 0., PAD.0);
    let pieces = plan.pieces;
    let fit = plan.fit_row(d, row.w);
    let d = &Drawing { shown: &fit.shown, ..*d };
    let measure = |part| match part {
        Part::Title => fit.text.min(plan.widths.title + plan.widths.note),
        _ if part.droppable() => plan
            .widths
            .pieces
            .iter()
            .find(|(p, _)| part.drops().contains(p) && d.shows(*p))
            .map_or(0., |(_, width)| *width - bar_row::GAP),
        _ => fixed_width(d, part),
    };
    // Only shorten the driver after dropping what can go, including
    // when a partial drop order or a live microphone pins other controls.
    let room = row.w - pieces.iter().map(|&p| bar_row::spaced(measure(p))).sum::<f32>();
    let driver = room.clamp(plan.driver.minimum, plan.driver.full);
    let measure = |part| if part == Part::Driver { driver } else { measure(part) };
    let mut canvas = Canvas { s, fonts, look: d.look };
    for (piece, slot) in bar_row::slots(row, pieces, measure) {
        paint(&mut canvas, d, pane, piece, slot);
    }
    fit.dropped
}

impl Plan<'_> {
    fn fit_row(&mut self, d: &Drawing, room: f32) -> panebar::Fit {
        let fixed = |part| match part {
            Part::Title => bar_row::GAP,
            Part::Driver => bar_row::spaced(self.driver.full),
            _ => bar_row::spaced(fixed_width(d, part)),
        };
        self.widths.fixed = self.pieces.iter().copied().map(fixed).sum();
        if !self.pieces.contains(&Part::Title) {
            self.widths.title = 0.;
            self.widths.note = 0.;
        }
        self.widths.pieces.retain(|(p, _)| self.pieces.iter().any(|part| part.drops().contains(p)));
        for (piece, width) in &mut self.widths.pieces {
            *width = bar_row::spaced(content_width(*piece, *width));
        }
        fit(&self.widths, room + bar_row::GAP, self.order)
    }
}

pub(super) fn fit(widths: &Widths, room: f32, order: &[Part]) -> panebar::Fit {
    let drops: Vec<_> = order.iter().flat_map(|part| part.drops()).copied().collect();
    panebar::fit_in_order(widths, room, &drops)
}

/// Default measurements include the track divider or a trailing gap.
fn content_width(piece: Piece, width: f32) -> f32 {
    match piece {
        Piece::QuickActionsInline | Piece::QuickActionsMenu => width - actions::DIVIDER,
        Piece::Mic | Piece::Invite | Piece::Browser | Piece::Zoom | Piece::Split => width,
        _ => width - GAP,
    }
}

fn fixed_width(d: &Drawing, part: Part) -> f32 {
    match part {
        Part::Icon => PROGRAM,
        Part::State => DOT,
        Part::Close => actions::BUTTON,
        Part::Chat => d.chat.map_or(0., |(_, width)| width),
        Part::Shells => d.shells.map_or(0., |(_, width)| width),
        _ => bar_row::width(part),
    }
}

fn paint(c: &mut Canvas, d: &Drawing, pane: &Pane, part: Part, at: Rect) {
    let right = at.right();
    match part {
        Part::Icon => icon_chip(c.s, c.fonts, d, at.x),
        Part::State => c.s.dot(at.x + DOT / 2., d.mid(), DOT, state_dot(d, pane)),
        Part::Title => {
            title_words(c.s, c.fonts, d, at.x, at.w);
        }
        Part::Driver => people::driver_in(c.s, c.fonts, d, right, at.x),
        Part::Members => {
            people::members(c.s, c.fonts, d, right);
        }
        Part::Bell | Part::Cropped => {
            marks(c.s, c.fonts, &Drawing { shown: part.drops(), ..*d }, right);
        }
        Part::Logo | Part::Collapse | Part::WindowButtons => bar_row::draw(c, d.w, part, at, Target::ToggleSidebar),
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
