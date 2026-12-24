//! The changes view's own icon buttons: Stage all and Unstage all (two
//! boxes, the front one ticked or dashed), Discard changes and Discard
//! hunk (an eraser), Delete file (a bin) and Restore file (a page with an
//! arrow rising from its foot). Strokes on a 24-unit grid, each with one
//! meaning (client.md, "Icons").

use crate::language::Said;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::ui::canvas::Canvas;
use crate::ui::scene::{Scene, Target};
use yori_client::git::DiscardKind;

/// An icon button's side, and its icon's.
pub(super) const BUTTON: f32 = 22.0;
const ICON: f32 = 12.0;
/// Every icon's one stroke, 1.5 px at 1×.
const STROKE: f32 = 1.5;

/// Which icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Icon {
    StageAll,
    UnstageAll,
    Eraser,
    Bin,
    Restore,
}

impl Icon {
    /// A discard's icon.
    pub(super) fn of(kind: DiscardKind) -> Icon {
        match kind {
            DiscardKind::Changes | DiscardKind::Hunk => Icon::Eraser,
            DiscardKind::Delete => Icon::Bin,
            DiscardKind::Restore => Icon::Restore,
        }
    }

    fn draw(self, s: &mut Scene, g: Grid, colour: Rgba) {
        let strokes: &[&[(f32, f32)]] = match self {
            Icon::StageAll => &[BACK_BOX, FRONT_BOX, &[(6.5, 15.0), (9.0, 17.5), (14.0, 12.5)]],
            Icon::UnstageAll => &[BACK_BOX, FRONT_BOX, &[(6.5, 15.0), (13.5, 15.0)]],
            // A slanted block, where its rubber starts, and the line it rubs.
            Icon::Eraser => &[
                &[(4.0, 14.0), (13.0, 5.0), (20.0, 12.0), (11.0, 21.0), (4.0, 14.0)],
                &[(8.5, 9.5), (15.5, 16.5)],
                &[(11.0, 21.5), (21.0, 21.5)],
            ],
            // A lid with its handle, a body with two lines.
            Icon::Bin => &[
                &[(3.0, 6.0), (21.0, 6.0)],
                &[(9.0, 6.0), (9.0, 3.0), (15.0, 3.0), (15.0, 6.0)],
                &[(5.5, 6.0), (6.5, 21.0), (17.5, 21.0), (18.5, 6.0)],
                &[(10.0, 10.0), (10.0, 17.0)],
                &[(14.0, 10.0), (14.0, 17.0)],
            ],
            // A page, its corner folded, an arrow rising from its foot.
            Icon::Restore => &[
                &[(9.0, 21.0), (5.0, 21.0), (5.0, 3.0), (14.0, 3.0), (19.0, 8.0), (19.0, 21.0), (15.0, 21.0)],
                &[(14.0, 3.0), (14.0, 8.0), (19.0, 8.0)],
                &[(12.0, 23.0), (12.0, 12.0)],
                &[(8.5, 15.5), (12.0, 12.0), (15.5, 15.5)],
            ],
        };
        for stroke in strokes {
            for pair in stroke.windows(2) {
                s.line(g.at(pair[0]), g.at(pair[1]), STROKE, colour);
            }
        }
    }
}

/// The box behind: only its corner shows above and right of the front one.
const BACK_BOX: &[(f32, f32)] = &[(8.0, 5.0), (8.0, 3.0), (21.0, 3.0), (21.0, 16.0), (19.0, 16.0)];
/// The front box, whole.
const FRONT_BOX: &[(f32, f32)] = &[(3.0, 8.0), (17.0, 8.0), (17.0, 22.0), (3.0, 22.0), (3.0, 8.0)];

/// The 24-unit grid placed centred on a point.
#[derive(Clone, Copy)]
struct Grid {
    cx: f32,
    cy: f32,
    k: f32,
}

impl Grid {
    fn at(self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.cx + (x - 12.0) * self.k, self.cy + (y - 12.0) * self.k)
    }
}

/// One icon button as drawn.
pub(super) struct IconButton {
    /// Its icon.
    pub icon: Icon,
    /// What a click on it is.
    pub target: Target,
    /// What it does, or, dimmed, why it can't: its tooltip and its name.
    pub label: Said,
    /// It can't be clicked now.
    pub dimmed: bool,
}

/// Draw `button` in `at`: its icon in the label colour, lit and brighter
/// while hovered, muted while dimmed.
pub(super) fn icon_button(c: &mut Canvas, at: Rect, button: IconButton) {
    let ui = c.ui();
    let hovered = !button.dimmed && c.look.hover.as_ref() == Some(&button.target);
    if hovered {
        c.s.rect(at, ui.selected, 4.0);
    }
    let colour = match (button.dimmed, hovered) {
        (true, _) => ui.muted,
        (false, true) => ui.text,
        (false, false) => ui.label,
    };
    let grid = Grid { cx: at.x + at.w / 2.0, cy: at.y + at.h / 2.0, k: ICON / 24.0 };
    button.icon.draw(c.s, grid, colour);
    c.s.hit_area(at, button.target, c.look.show(button.label));
}
