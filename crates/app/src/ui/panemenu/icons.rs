//! The pane menu's icons: strokes on a 24-unit
//! grid, as the pane bar's (client.md, Icons), one for each of its rows.

use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::PaneMenuAction;
use crate::ui::scene::Scene;

/// `action`'s icon in the square `at`.
pub(super) fn draw(s: &mut Scene, action: PaneMenuAction, at: Rect, colour: Rgba) {
    let (cx, cy, size) = (at.x + at.w / 2.0, at.y + at.h / 2.0, at.w);
    let k = size / 24.0;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    let stroke = 2.0 * k;
    let outline = |s: &mut Scene, (x, y): (f32, f32), (w, h): (f32, f32), r: f32| {
        let (x, y) = p(x, y);
        s.boxed(Rect::new(x, y, w * k, h * k), Rgba::default(), colour, stroke, r * k);
    };
    match action {
        PaneMenuAction::CopyLink => {
            outline(s, (2.0, 8.0), (12.0, 8.0), 4.0);
            outline(s, (10.0, 8.0), (12.0, 8.0), 4.0);
        }
        PaneMenuAction::Copy => {
            outline(s, (8.0, 8.0), (13.0, 13.0), 3.0);
            s.line(p(4.0, 15.0), p(4.0, 6.0), stroke, colour);
            s.line(p(4.0, 4.5), p(15.0, 4.5), stroke, colour);
        }
        PaneMenuAction::Paste => {
            outline(s, (5.0, 5.0), (14.0, 16.0), 3.0);
            outline(s, (9.0, 3.0), (6.0, 4.0), 1.5);
        }
        PaneMenuAction::Echo => {
            let body = [(4.0, 9.0), (8.0, 9.0), (13.0, 5.0), (13.0, 19.0), (8.0, 15.0), (4.0, 15.0), (4.0, 9.0)];
            for pair in body.windows(2) {
                s.line(p(pair[0].0, pair[0].1), p(pair[1].0, pair[1].1), stroke, colour);
            }
            s.line(p(17.0, 9.5), p(17.0, 14.5), stroke, colour);
            s.line(p(20.5, 7.0), p(20.5, 17.0), stroke, colour);
        }
        PaneMenuAction::StopEcho => {
            let (x, y) = p(7.0, 7.0);
            s.rect(Rect::new(x, y, 10.0 * k, 10.0 * k), colour, 2.0 * k);
        }
        PaneMenuAction::SplitRight => crate::ui::panebar::icons::split_icon(s, cx, cy, size, colour),
        PaneMenuAction::SplitDown => {
            outline(s, (3.0, 4.0), (18.0, 16.0), 3.0);
            s.line(p(3.0, 12.0), p(21.0, 12.0), stroke, colour);
        }
        PaneMenuAction::Keep => crate::ui::files::pin_icon(s, cx - size / 2.0, cy - size / 2.0, size, true, colour),
        PaneMenuAction::DontKeep => {
            crate::ui::files::pin_icon(s, cx - size / 2.0, cy - size / 2.0, size, false, colour);
            s.line(p(4.0, 20.0), p(20.0, 4.0), stroke, colour);
        }
    }
}
