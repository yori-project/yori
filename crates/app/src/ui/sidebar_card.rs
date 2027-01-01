//! The sidebar's floating card: how far its rows and footer sit in from
//! its sides and foot, and covering what scrolled out of its rows' views
//! inside its rounded shape.

use super::scene::{Item, Look, Scene};
use crate::model::blocks::Spot;
use crate::model::layout::Rect;
use crate::model::sidebar::CARD_PADDING;

/// Where the rows' fills start and end in `card`: 6 px in from its sides, so
/// their icons and words, the labels, the logo and the avatar all start
/// 12 px in.
pub(super) fn rows_span(card: Rect) -> (f32, f32) {
    (card.x + CARD_PADDING, card.right() - CARD_PADDING)
}

/// The top of something `h` high at the sidebar's foot: the card's
/// padding over the card's foot.
pub(super) fn foot(card: Rect, h: f32) -> f32 {
    card.bottom() - CARD_PADDING - h
}

/// Cover what scrolled out of the rows' views in the sidebar's `column`:
/// each band, top to bottom, in the window's colour. The bands stay inside
/// the card, its corners round where a band meets its top or foot, and the
/// desk is painted again above and below it.
pub(super) fn cover_scrolled_out(s: &mut Scene, look: &Look, column: Spot, bands: &[(f32, f32)]) {
    let Spot { slot, content: card, .. } = column;
    let ui = &look.theme.ui;
    let (radius, desk) = look.theme.chrome.as_ref().map_or((0.0, ui.window), |c| (c.radius, c.desk));
    for &(top, bottom) in bands {
        let (top, bottom) = (top.max(card.y), bottom.min(card.bottom()));
        if bottom <= top {
            continue;
        }
        let band = Rect::new(card.x, top, card.w, bottom - top);
        let (round_top, round_foot) = (top <= card.y, bottom >= card.bottom());
        if !round_top && !round_foot {
            s.rect(band, ui.window, 0.0);
            continue;
        }
        if band.h < 2.0 * radius {
            // Too short for the card's corner: as much of it as it has.
            s.items.push(Item::Clip(Some(band)));
            s.rect(card, ui.window, radius);
            s.items.push(Item::Clip(None));
            continue;
        }
        s.rect(band, ui.window, radius);
        // Square again on the side that meets a view, not the card's edge.
        let square = match (round_top, round_foot) {
            (true, false) => Rect::new(band.x, top + radius, band.w, band.h - radius),
            (false, true) => Rect::new(band.x, top, band.w, band.h - radius),
            _ => continue,
        };
        s.rect(square, ui.window, 0.0);
    }
    s.rect(Rect { h: card.y - slot.y, ..slot }, desk, 0.0);
    s.rect(Rect { y: card.bottom(), h: slot.bottom() - card.bottom(), ..slot }, desk, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::keymap::Platform;
    use crate::model::theme::Theme;
    use crate::ui::terminal::Terminals;

    #[test]
    fn a_band_shorter_than_the_cards_corner_keeps_the_corner_round() {
        let theme = Theme::dark();
        let look = Look {
            languages: &Default::default(),
            theme: &theme,
            dressed: None,
            mono_size: 13.0,
            ui_size: 13.0,
            cell: (8.0, 20.0),
            platform: Platform::Mac,
            focused: true,
            hover: None,
            hover_in: None,
            pointer: (-1.0, -1.0),
            terminals: &Terminals::default(),
            blink_on: true,
            dragging: None,
            form: None,
            files: Default::default(),
            find: None,
            link: None,
        };
        let card = Rect::new(0.0, 0.0, 200.0, 600.0);
        let mut s = Scene::default();
        cover_scrolled_out(&mut s, &look, Spot { slot: card, within: card, content: card }, &[(0.0, 8.0)]);
        let band = Rect::new(0.0, 0.0, 200.0, 8.0);
        assert!(matches!(&s.items[0], Item::Clip(Some(clip)) if *clip == band), "{:?}", s.items[0]);
        let corner = theme.chrome.as_ref().expect("a floating theme").radius;
        assert!(corner > 4.0);
        let is_the_card = |item: &Item| format!("{item:?}").contains(&format!("radius: {corner:?}"));
        assert!(is_the_card(&s.items[1]), "{:?}", s.items[1]);
    }
}
