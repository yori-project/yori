//! The sidebar's floating card: how far its rows and footer sit in from
//! its sides and foot, and covering what scrolled out of its rows' views
//! inside its rounded shape. Without floating chrome the sidebar is flush
//! and these give its old padding.

use super::scene::{Look, Scene};
use crate::model::layout::Rect;

/// Floating, between the card's sides and foot and the rows' fills and
/// the footer's box.
const CARD_PADDING: f32 = 6.0;

/// Where the rows' fills start and end, in a sidebar `sw` wide: 6 px in
/// from the card's sides, so their icons and words, the labels, the logo
/// and the avatar all start 12 px in; flush, the old padding (12px 8px
/// 10px 10px).
pub(super) fn rows_span(card: Option<Rect>, sw: f32) -> (f32, f32) {
    match card {
        Some(c) => (c.x + CARD_PADDING, c.right() - CARD_PADDING),
        None => (10.0, sw - 8.0),
    }
}

/// The top of something `h` high at the sidebar's foot: the card's
/// padding over the card's foot, or 10 px over the window's (`height`).
pub(super) fn foot(card: Option<Rect>, height: f32, h: f32) -> f32 {
    match card {
        Some(c) => c.bottom() - CARD_PADDING - h,
        None => height - 10.0 - h,
    }
}

/// Cover what scrolled out of the rows' views (in the sidebar's `whole`
/// height): each band, top to bottom, in the window's colour. Floating,
/// the bands stay inside the card, its corners round where a band meets
/// its top or foot, and the desk is painted again above and below it.
pub(super) fn cover_scrolled_out(s: &mut Scene, look: &Look, card: Option<Rect>, whole: Rect, bands: [(f32, f32); 3]) {
    let (sw, height) = (whole.w, whole.h);
    let ui = &look.theme.ui;
    let Some((card, chrome)) = card.zip(look.theme.chrome.as_ref()) else {
        for (top, bottom) in bands {
            s.rect(Rect::new(0.0, top, sw, (bottom - top).max(0.0)), ui.window, 0.0);
        }
        return;
    };
    for (top, bottom) in bands {
        let (top, bottom) = (top.max(card.y), bottom.min(card.bottom()));
        if bottom <= top {
            continue;
        }
        let band = Rect::new(card.x, top, card.w, bottom - top);
        let r = chrome.radius.min(band.h / 2.0);
        let (round_top, round_foot) = (top <= card.y, bottom >= card.bottom());
        if !round_top && !round_foot {
            s.rect(band, ui.window, 0.0);
            continue;
        }
        s.rect(band, ui.window, r);
        // Square again on the side that meets a view, not the card's edge.
        let square = match (round_top, round_foot) {
            (true, false) => Rect::new(band.x, top + r, band.w, band.h - r),
            (false, true) => Rect::new(band.x, top, band.w, band.h - r),
            _ => continue,
        };
        s.rect(square, ui.window, 0.0);
    }
    s.rect(Rect::new(0.0, 0.0, sw, card.y), chrome.desk, 0.0);
    s.rect(Rect::new(0.0, card.bottom(), sw, height - card.bottom()), chrome.desk, 0.0);
}
