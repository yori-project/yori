//! The chat panel's icons, drawn as the canvas strokes them (24-unit
//! boxes, round lines 2 units wide): expand, back beside the panes, the
//! panel's own collapse, and the chat mark on a pane bar's chat button.

use super::super::scene::Scene;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;

/// Which icon.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Icon {
    /// Arrows out: expand.
    Expand,
    /// Arrows in: back beside the panes.
    Shrink,
    /// The panel, a chevron into it: collapse.
    Collapse,
    /// A speech bubble: the chat.
    Bubble,
}

/// A stroke from one point to another, in the icon's 24-unit box.
type Stroke = ((f32, f32), (f32, f32));

/// A rounded outline in the icon's box: x, y, width, height, radius.
type Outline = (f32, f32, f32, f32, f32);

/// Each icon's strokes, and its outline if it has one, as the canvas draws
/// them.
fn shape(icon: Icon) -> (&'static [Stroke], Option<Outline>) {
    const PANEL: Option<Outline> = Some((3., 4., 18., 16., 3.));
    match icon {
        Icon::Expand => (
            &[
                ((14., 4.), (20., 4.)),
                ((20., 4.), (20., 10.)),
                ((20., 4.), (13., 11.)),
                ((10., 20.), (4., 20.)),
                ((4., 20.), (4., 14.)),
                ((4., 20.), (11., 13.)),
            ],
            None,
        ),
        Icon::Shrink => (
            &[
                ((4., 14.), (10., 14.)),
                ((10., 14.), (10., 20.)),
                ((10., 14.), (4., 20.)),
                ((20., 10.), (14., 10.)),
                ((14., 10.), (14., 4.)),
                ((14., 10.), (20., 4.)),
            ],
            None,
        ),
        Icon::Collapse => (&[((15., 4.), (15., 20.)), ((8., 10.), (10., 12.)), ((10., 12.), (8., 14.))], PANEL),
        Icon::Bubble => (&[((7., 17.), (7., 20.)), ((7., 20.), (11., 17.))], Some((3., 5., 18., 12., 2.))),
    }
}

/// Draw `icon` in `rect` (a square), in `colour`.
pub(super) fn draw(s: &mut Scene, icon: Icon, rect: Rect, colour: Rgba) {
    let u = rect.w / 24.0;
    let at = |(x, y): (f32, f32)| (rect.x + x * u, rect.y + y * u);
    let (strokes, outlined) = shape(icon);
    for (a, b) in strokes {
        s.line(at(*a), at(*b), 2.0 * u, colour);
    }
    if let Some((x, y, w, h, radius)) = outlined {
        outline(s, Rect::new(rect.x + x * u, rect.y + y * u, w * u, h * u), radius * u, 2.0 * u, colour);
    }
}

/// A rounded rectangle's outline.
fn outline(s: &mut Scene, rect: Rect, radius: f32, width: f32, colour: Rgba) {
    s.boxed(rect, Rgba::default(), colour, width, radius);
}
