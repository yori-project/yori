//! A pane's port chips (client.md, Pane bar): after the branch and the
//! diff, a soft pill for each port drawn (`3000 ↗`), then "+N" for the
//! rest, whose menu opens them. Each opens its port in the browser.

use super::{Drawing, GAP, PILL, PILL_PAD, pill_fill, text};
use crate::model::forwards::{Hit, open_port_words};
use crate::model::panebar::ports::{drawn, more_text};
use crate::model::panebar::{Bar, Piece};
use crate::ui::scene::{Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};

/// The chips' width, each pill's gap included (0 for none).
pub(super) fn width(measure: &mut impl FnMut(&str) -> f32, bar: &Bar) -> f32 {
    let words = drawn(&bar.ports).iter().map(|c| c.text()).chain(more_text(&bar.ports));
    words.map(|w| measure(&w) + 2.0 * PILL_PAD + GAP).sum()
}

/// The chips from `x`: where they end.
pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, x: f32) -> f32 {
    if !d.shows(Piece::Ports) {
        return x;
    }
    let machine = d.w.panes.get(&d.pane).and_then(|p| d.w.machines.get(&p.machine)).map_or("", |m| m.name.as_str());
    let chips = drawn(&d.bar.ports).iter().map(|c| Chip {
        words: c.text(),
        target: Target::Forwards(Hit::Port(d.pane, c.port)),
        name: open_port_words(c.port, machine),
    });
    let more = more_text(&d.bar.ports).map(|words| Chip {
        words,
        target: Target::Forwards(Hit::MorePorts(d.pane)),
        name: format!("More ports of {machine}"),
    });
    let mut x = x;
    for c in chips.chain(more) {
        x = chip(s, fonts, d, x, c);
    }
    x
}

/// A chip: what it says, what a click on it does, and what it is called.
struct Chip {
    words: String,
    target: Target,
    name: String,
}

/// `c` at `x`, brighter when hovered: where it ends.
fn chip(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, x: f32, c: Chip) -> f32 {
    let (ui, size) = (d.ui(), d.size());
    let hovered = d.hovered(&c.target);
    let pill = d.pill(x, fonts.measure(Face::Ui, size, &c.words) + 2.0 * PILL_PAD);
    s.rect(pill, pill_fill(ui, hovered), PILL / 2.0);
    let y = baseline(fonts, Face::Ui, size, d.at.y, d.at.h);
    let colour = if hovered { ui.pane_bar_title } else { ui.secondary };
    text(s, pill.x + PILL_PAD, y, Face::Ui, size, colour, c.words);
    s.hit_area(pill, c.target, c.name);
    pill.right() + GAP
}
