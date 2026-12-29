//! The pane menu's icons: strokes on a 24-unit
//! grid, as the pane bar's (client.md, Icons), one for each of its rows.

use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::PaneMenuAction;
use crate::ui::scene::Scene;

/// `action`'s icon in the square `at`.
pub(super) fn draw(s: &mut Scene, action: &PaneMenuAction, at: Rect, colour: Rgba) {
    let g = Grid { at, colour };
    match action {
        PaneMenuAction::OpenFilePath => {
            crate::ui::files::file_icon(s, g.at.x + 1.0, g.at.y + 1.0, 11.0, g.colour);
        }
        PaneMenuAction::CopyLink | PaneMenuAction::Copy | PaneMenuAction::Paste => clipboard(s, &g, action),
        PaneMenuAction::Echo | PaneMenuAction::StopEcho => voice(s, &g, action),
        PaneMenuAction::SplitRight | PaneMenuAction::SplitDown => split(s, &g, action),
        PaneMenuAction::ForkConversation => {
            let (cx, cy) = g.p(12.0, 12.0);
            crate::ui::changes::branch_icon(s, cx, cy, at.w, colour);
        }
        PaneMenuAction::Keep | PaneMenuAction::DontKeep => keep(s, &g, action),
        // Lines of text, and a plus.
        PaneMenuAction::CreateSnippet => {
            g.line(s, [4.0, 6.0], [20.0, 6.0]);
            g.line(s, [4.0, 12.0], [12.0, 12.0]);
            g.line(s, [4.0, 18.0], [9.0, 18.0]);
            g.line(s, [17.0, 12.0], [17.0, 20.0]);
            g.line(s, [13.0, 16.0], [21.0, 16.0]);
        }
        // An arrow up and out, as a port chip's `↗`.
        PaneMenuAction::Block(_) | PaneMenuAction::OpenPort(_) | PaneMenuAction::Handover => {
            g.line(s, [6.0, 18.0], [18.0, 6.0]);
            g.line(s, [9.0, 6.0], [18.0, 6.0]);
            g.line(s, [18.0, 6.0], [18.0, 15.0]);
        }
    }
}

/// "Copy link", "Copy" and "Paste".
fn clipboard(s: &mut Scene, g: &Grid, action: &PaneMenuAction) {
    match action {
        PaneMenuAction::CopyLink => {
            g.outline(s, [2.0, 8.0], [12.0, 8.0], 4.0);
            g.outline(s, [10.0, 8.0], [12.0, 8.0], 4.0);
        }
        PaneMenuAction::Copy => {
            g.outline(s, [8.0, 8.0], [13.0, 13.0], 3.0);
            g.line(s, [4.0, 15.0], [4.0, 6.0]);
            g.line(s, [4.0, 4.5], [15.0, 4.5]);
        }
        _ => {
            g.outline(s, [5.0, 5.0], [14.0, 16.0], 3.0);
            g.outline(s, [9.0, 3.0], [6.0, 4.0], 1.5);
        }
    }
}

/// "Echo" (a speaker) and "Stop echo" (a square).
fn voice(s: &mut Scene, g: &Grid, action: &PaneMenuAction) {
    if *action == PaneMenuAction::StopEcho {
        let (x, y) = g.p(7.0, 7.0);
        s.rect(Rect::new(x, y, 10.0 * g.k(), 10.0 * g.k()), g.colour, 2.0 * g.k());
        return;
    }
    let body = [[4.0, 9.0], [8.0, 9.0], [13.0, 5.0], [13.0, 19.0], [8.0, 15.0], [4.0, 15.0], [4.0, 9.0]];
    for pair in body.windows(2) {
        g.line(s, pair[0], pair[1]);
    }
    g.line(s, [17.0, 9.5], [17.0, 14.5]);
    g.line(s, [20.5, 7.0], [20.5, 17.0]);
}

/// "Split right" (the pane bar's split icon) and "Split down".
fn split(s: &mut Scene, g: &Grid, action: &PaneMenuAction) {
    if *action == PaneMenuAction::SplitRight {
        let (cx, cy) = g.p(12.0, 12.0);
        crate::ui::panebar::icons::split_icon(s, cx, cy, g.at.w, g.colour);
        return;
    }
    g.outline(s, [3.0, 4.0], [18.0, 16.0], 3.0);
    g.line(s, [3.0, 12.0], [21.0, 12.0]);
}

/// "Keep terminal" (a pin) and "Don't keep terminal" (a pin struck out).
fn keep(s: &mut Scene, g: &Grid, action: &PaneMenuAction) {
    let kept = *action == PaneMenuAction::Keep;
    crate::ui::files::pin_icon(s, g.at.x, g.at.y, g.at.w, kept, g.colour);
    if !kept {
        g.line(s, [4.0, 20.0], [20.0, 4.0]);
    }
}

/// An icon's square, `at`, on a 24-unit grid, and its colour.
struct Grid {
    at: Rect,
    colour: Rgba,
}

impl Grid {
    /// Pixels to a grid unit.
    fn k(&self) -> f32 {
        self.at.w / 24.0
    }

    /// The point `(x, y)` of the grid.
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        let (cx, cy) = (self.at.x + self.at.w / 2.0, self.at.y + self.at.h / 2.0);
        (cx + (x - 12.0) * self.k(), cy + (y - 12.0) * self.k())
    }

    /// A stroke from `from` to `to`.
    fn line(&self, s: &mut Scene, from: [f32; 2], to: [f32; 2]) {
        s.line(self.p(from[0], from[1]), self.p(to[0], to[1]), 2.0 * self.k(), self.colour);
    }

    /// A box's outline at `at`, `size` big, its corners `r`.
    fn outline(&self, s: &mut Scene, at: [f32; 2], size: [f32; 2], r: f32) {
        let (x, y) = self.p(at[0], at[1]);
        let k = self.k();
        s.boxed(Rect::new(x, y, size[0] * k, size[1] * k), Rgba::default(), self.colour, 2.0 * k, r * k);
    }
}
