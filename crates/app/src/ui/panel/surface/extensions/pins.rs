//! Where an extension comes from and how its release was reviewed, as
//! small pills beside its name.
use super::*;
use crate::{model::theme::Rgba, panel::package::Approval};

const HEIGHT: f32 = 22.;
const PAD: f32 = 10.;
const GAP: f32 = 6.;

/// An extension's pills, measured.
pub(super) struct Pins {
    /// All of them side by side.
    pub width: f32,
    pins: Vec<Pin>,
}

struct Pin {
    label: Shown,
    colour: Rgba,
    width: f32,
}

pub(super) fn of(c: &mut Canvas, e: &Entry) -> Pins {
    let ui = c.ui();
    let official = e.listing.as_ref().is_some_and(|l| l.official);
    let source = (e.provenance(), if official { ui.accent } else { ui.secondary });
    let mut width = -GAP;
    let mut pins = vec![];
    for (label, colour) in [source, review(c, e.package.approval)] {
        let label = c.look.show(label);
        let width_of_label = c.measure(style(c, colour), label.text()).ceil();
        let pin = Pin { label, colour, width: width_of_label + 2. * PAD };
        width += pin.width + GAP;
        pins.push(pin);
    }
    Pins { width, pins }
}

fn review(c: &Canvas, approval: Approval) -> (Message, Rgba) {
    let ui = c.ui();
    match approval {
        Approval::Approved | Approval::Offline(true) => (says::approved(), ui.running),
        Approval::Unlisted | Approval::Offline(false) => (says::unapproved(), ui.unreachable),
        Approval::Blocked => (says::blocked(), ui.needs_you_text),
        // Its page and the list say the rest: what to do about it.
        _ => (says::unchecked(), ui.needs_you_text),
    }
}

fn style(c: &Canvas, colour: Rgba) -> Type {
    Type { face: Face::UiMedium, size: c.look.ui_size * 12. / 13., colour }
}

impl Pins {
    /// Side by side from the left of `row`, centred in its height.
    pub fn draw(&self, c: &mut Canvas, row: Rect) {
        let mut x = row.x;
        for pin in &self.pins {
            let r = Rect::new(x, row.y + (row.h - HEIGHT) / 2., pin.width, HEIGHT);
            c.s.rect(r, pin.colour.with_alpha(0.14), HEIGHT / 2.);
            c.text(Rect { x: r.x + PAD, ..r }, style(c, pin.colour), pin.label.clone());
            x = r.right() + GAP;
        }
    }
}
