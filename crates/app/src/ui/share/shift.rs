//! Everything in a scene moved down (or up, scrolled): how the dialog's
//! body scrolls under its title. Its own module as one pass over every
//! kind of item a scene holds.

use crate::model::layout::Rect;
use crate::ui::scene::{Item, Scene};

/// Everything in `body` moved down by `dy` (up, scrolled).
pub(in crate::ui) fn shift(body: &mut Scene, dy: f32) {
    if dy == 0.0 {
        return;
    }
    let down = |r: &mut Rect| r.y += dy;
    for item in &mut body.items {
        match item {
            Item::Paint(p) => down(&mut std::sync::Arc::make_mut(p).rect),
            Item::Rect { rect, .. } | Item::Svg { rect, .. } | Item::Surface { rect, .. } => down(rect),
            Item::Text { baseline, .. } | Item::Glyph { baseline, .. } => *baseline += dy,
            Item::Triangle { points, .. } => points.iter_mut().for_each(|p| p.1 += dy),
            Item::Line { from, to, .. } => {
                from.1 += dy;
                to.1 += dy;
            }
            Item::Clip(Some(r)) => down(r),
            Item::Clip(None) | Item::Snapshot(_) => {}
        }
    }
    for h in &mut body.hits {
        down(&mut h.rect);
    }
}
