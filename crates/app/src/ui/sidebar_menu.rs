//! Sidebar right-click context menu card, drawn with `menu_look` over the
//! scene: tailored per machine, pin, folder, or file row.

use super::canvas::{Canvas, Type};
use super::menu_look::{self, Lit};
use super::panemenu::{self, DIVIDER, EDGE, PAD, ROW};
use super::scene::{Look, Scene, Target};
use super::text::{Face, Fonts};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::model::workspace::files::{SidebarMenu, SidebarMenuItem};

/// Hit target for the sidebar context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Item(usize),
    Card,
    Outside,
}

const WIDTH: f32 = 200.0;
const LABEL_X: f32 = 12.0;

/// Draw the open sidebar context `menu` over the scene.
pub(super) fn draw(s: &mut Scene, w: &Workspace, menu: &SidebarMenu, look: &Look, fonts: &mut Fonts) {
    let items = w.sidebar_menu_items();
    if items.is_empty() {
        return;
    }
    let ui = &look.theme.ui;
    let (ww, wh) = s.size;
    s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::SidebarMenu(Hit::Outside));
    let dividers = items.iter().filter(|i| i.divided).count();
    let height = PAD + items.len() as f32 * ROW + dividers as f32 * DIVIDER + PAD;
    let card_w = menu_width(&items, look, fonts, ww);
    let card = panemenu::place(Rect::new(menu.at.0, menu.at.1, card_w, height), (ww, wh));
    menu_look::card(s, ui, card);
    s.unnamed_area(card, Target::SidebarMenu(Hit::Card));

    let inner = card.x + PAD;
    let room = card.w - 2.0 * PAD;
    let mut y = card.y + PAD;
    let mut c = Canvas { s, look, fonts };
    for (i, item) in items.iter().enumerate() {
        if item.divided {
            let mid = (y + DIVIDER / 2.0).round();
            c.s.rect(Rect::new(inner + 8.0, mid, room - 16.0, 1.0), ui.dialog_border, 0.0);
            y += DIVIDER;
        }
        let row = Rect::new(inner, y, room, ROW);
        draw_row(&mut c, row, MenuRow { index: i, item, selected: menu.selected == Some(i) });
        y += ROW;
    }
}

fn menu_width(items: &[SidebarMenuItem], look: &Look, fonts: &mut Fonts, most: f32) -> f32 {
    let widest = items
        .iter()
        .map(|item| {
            let label = look.show(item.label.clone());
            LABEL_X * 2.0 + fonts.measure(Face::UiMedium, look.ui_size, label.text())
        })
        .fold(0.0, f32::max);
    (widest.ceil() + 2.0 * PAD).max(WIDTH).min((most - 2.0 * EDGE).max(WIDTH))
}

/// One row of the menu, as it is now.
struct MenuRow<'a> {
    index: usize,
    item: &'a SidebarMenuItem,
    /// The keyboard is on it.
    selected: bool,
}

fn draw_row(c: &mut Canvas, row: Rect, of_menu: MenuRow) {
    let MenuRow { index, item, selected } = of_menu;
    let ui = c.ui();
    let target = Target::SidebarMenu(Hit::Item(index));
    let dimmed = item.dimmed.is_some();
    let hovered = !dimmed && c.look.hover.as_ref() == Some(&target);
    menu_look::row(c.s, ui, row, Lit::of(!dimmed && selected, hovered));
    let colour = if dimmed {
        ui.muted.with_alpha(0.6)
    } else if selected || hovered {
        ui.text
    } else {
        ui.secondary
    };
    let label = c.look.show(item.label.clone());
    let room = Rect::new(row.x + LABEL_X, row.y, row.w - 2.0 * LABEL_X, row.h);
    c.fitted_shown(room, Type { face: Face::UiMedium, size: c.look.ui_size, colour }, label.clone());
    let tip = item.dimmed.clone().map_or(label, |why| c.look.show(why));
    c.s.hit_area(row, target, tip);
}
