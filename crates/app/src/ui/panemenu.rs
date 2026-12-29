//! The pane menu draws the actions for a right click in a pane or
//! a pane's ports not drawn on its bar. It takes the new-tab menu's look
//! (`newtab.rs`), the dialog's fill and border at radius 10, its
//! rows the sidebar's (30 px, radius 7, the selected fill), each with
//! its name and its key at the right; a dimmed row in the muted colour.
//! Its corner is at the pointer, moved to stay inside the window.

mod icons;

use super::canvas::Canvas;
use super::menu_look::{self, Lit};
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::language::Shown;
use crate::model::layout::Rect;
use crate::model::workspace::{PaneMenu, PaneMenuItem, PaneMenuSelection, Workspace};

/// The card's least width.
pub const WIDTH: f32 = 236.0;
/// A row's height.
pub const ROW: f32 = 34.0;
/// A row's icon, and where its words start.
const ICON: f32 = 15.0;
const LABEL_X: f32 = 34.0;
/// The room around a row's key: before it, and after it to the row's end.
const BEFORE_KEY: f32 = 8.0;
const AFTER_KEY: f32 = 7.0;
/// The room a divider takes, the line in its middle.
pub(super) const DIVIDER: f32 = 9.0;
/// The card's padding.
pub(super) const PAD: f32 = 6.0;
/// The room kept between the card and the window's edge.
pub(super) const EDGE: f32 = 8.0;

/// Where `card` goes, its corner at the pointer: moved left and up to stay
/// inside a window of `size`.
pub fn place(card: Rect, size: (f32, f32)) -> Rect {
    let x = card.x.min(size.0 - card.w - EDGE).max(EDGE);
    let y = card.y.min(size.1 - card.h - EDGE).max(EDGE);
    Rect::new(x.round(), y.round(), card.w, card.h)
}

/// How wide the card is: room for each row's words whole, beside its key,
/// in a window `most` wide.
fn width(items: &[PaneMenuItem], look: &Look, fonts: &mut Fonts, most: f32) -> f32 {
    let row = |item: &PaneMenuItem| {
        let label = look.languages.show(&item.action.label());
        let key = if item.key.is_empty() { 0.0 } else { menu_look::keycap_width(look, fonts, &item.key) + AFTER_KEY };
        LABEL_X + fonts.measure(Face::UiMedium, look.ui_size, label.text()) + BEFORE_KEY + key
    };
    let widest = items.iter().map(row).fold(0.0, f32::max);
    (widest.ceil() + 2.0 * PAD).max(WIDTH).min(most - 2.0 * EDGE)
}

/// Draw `menu` over everything, with its hits on top: a click on a row
/// picks it, a click outside closes it.
pub fn draw(s: &mut Scene, w: &Workspace, menu: &PaneMenu, look: &Look, fonts: &mut Fonts) {
    let items = w.pane_menu_items();
    if items.is_empty() {
        return;
    }
    let ui = &look.theme.ui;
    let (ww, wh) = s.size;
    s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::PaneMenuOutside);
    let dividers = items.iter().filter(|i| i.divided).count();
    let height = PAD + items.len() as f32 * ROW + dividers as f32 * DIVIDER + PAD;
    let card = place(Rect::new(menu.at.0, menu.at.1, width(&items, look, fonts, ww), height), (ww, wh));
    menu_look::card(s, ui, card);
    s.unnamed_area(card, Target::PaneMenuCard);

    let inner = card.x + PAD;
    let room = card.w - 2.0 * PAD;
    let mut y = card.y + PAD;
    let mut canvas = Canvas { s, look, fonts };
    let selected = menu.selected_index(&items);
    for (i, item) in items.iter().enumerate() {
        if item.divided {
            let mid = (y + DIVIDER / 2.0).round();
            canvas.s.rect(Rect::new(inner + 8.0, mid, room - 16.0, 1.0), ui.dialog_border, 0.0);
            y += DIVIDER;
        }
        draw_row(&mut canvas, Rect::new(inner, y, room, ROW), item, menu.selection(i, item), selected == Some(i));
        y += ROW;
    }
}

/// Draw one row of the pane menu.
fn draw_row(c: &mut Canvas, row: Rect, item: &PaneMenuItem, selection: PaneMenuSelection, selected: bool) {
    let ui = &c.look.theme.ui;
    let base = c.look.ui_size;
    let target = Target::PaneMenuItem(selection);
    let hovered = !item.dimmed && c.look.hover.as_ref() == Some(&target);
    menu_look::row(c.s, ui, row, Lit::of(!item.dimmed && selected, hovered));
    let (name, key) = if item.dimmed {
        (ui.muted.with_alpha(0.6), ui.muted.with_alpha(0.6))
    } else if selected || hovered {
        (ui.text, ui.label)
    } else {
        (ui.secondary, ui.label)
    };
    let kx = if item.key.is_empty() {
        row.right()
    } else {
        menu_look::keycap(
            c.s,
            c.look,
            c.fonts,
            Rect::new(row.right() - AFTER_KEY, row.y + ROW / 2.0, 0.0, 0.0),
            &item.key,
        )
    };
    icons::draw(c.s, &item.action, Rect::new(row.x + 10.0, row.y + (ROW - ICON) / 2.0, ICON, ICON), key);
    let label = c.look.languages.show(&item.action.label());
    let label = c.fonts.fit_shown(Face::UiMedium, base, label, (kx - BEFORE_KEY - row.x - LABEL_X).max(0.0));
    text(c.s, c.fonts, Face::UiMedium, base, row.x + LABEL_X, row.y, if item.dimmed { key } else { name }, label);
    c.s.hit_area(row, target, c.look.languages.show(&item.name));
}

/// One run of text in a row.
#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what (as `newtab`'s)
fn text(
    s: &mut Scene,
    fonts: &Fonts,
    face: Face,
    size: f32,
    x: f32,
    y: f32,
    colour: crate::model::theme::Rgba,
    t: Shown,
) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, ROW),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_opens_at_the_pointer_and_stays_inside_the_window() {
        let size = (800.0, 600.0);
        assert_eq!(place(Rect::new(100.0, 120.0, WIDTH, 200.0), size), Rect::new(100.0, 120.0, WIDTH, 200.0));
        // Near the right and bottom edges it moves left and up.
        let near = place(Rect::new(790.0, 590.0, WIDTH, 200.0), size);
        assert_eq!((near.right(), near.bottom()), (800.0 - EDGE, 600.0 - EDGE));
        // Never off the top-left either.
        assert_eq!(place(Rect::new(-5.0, -5.0, WIDTH, 200.0), size), Rect::new(EDGE, EDGE, WIDTH, 200.0));
    }

    #[test]
    fn an_empty_ports_menu_draws_nothing() {
        use crate::model::keymap::Platform;
        use crate::model::theme::Theme;
        use crate::model::workspace::PaneMenuRows;
        use crate::model::workspace::tests::connected_one;
        use crate::ui::terminal::Terminals;

        let (mut w, pane) = connected_one();
        let theme = Theme::dark();
        let terminals = Terminals::default();
        let look = Look {
            languages: &crate::language::Languages::default(),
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
            terminals: &terminals,
            blink_on: true,
            dragging: None,
            form: None,
            files: Default::default(),
            find: None,
            link: None,
        };
        let mut scene = Scene { size: (800.0, 600.0), ..Scene::default() };
        let menu = PaneMenu { pane, at: (40.0, 40.0), selected: None, rows: PaneMenuRows::Ports };
        w.win_mut().pane_menu = Some(menu.clone());
        draw(&mut scene, &w, &menu, &look, &mut Fonts::bundled());
        assert!(scene.items.is_empty());
        assert!(scene.hits.is_empty());
    }

    #[test]
    fn a_drawn_split_hit_does_not_become_fork_when_echo_finishes() {
        use crate::model::keymap::Platform;
        use crate::model::theme::Theme;
        use crate::model::workspace::PaneMenuAction;
        use crate::model::workspace::tests::connected_one;
        use crate::ui::terminal::Terminals;

        let (mut workspace, pane) = connected_one();
        workspace.echo_preview(None);
        workspace.open_pane_menu(pane, (40.0, 40.0), None);
        let theme = Theme::dark();
        let terminals = Terminals::default();
        let look = Look {
            languages: &crate::language::Languages::default(),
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
            terminals: &terminals,
            blink_on: true,
            dragging: None,
            form: None,
            files: Default::default(),
            find: None,
            link: None,
        };
        let mut scene = Scene { size: (800.0, 600.0), ..Scene::default() };
        let menu = workspace.win().pane_menu.as_ref().unwrap();
        draw(&mut scene, &workspace, menu, &look, &mut Fonts::bundled());
        let hit = scene.hits.iter().find(|hit| hit.label.text() == "Split down").unwrap();
        let Target::PaneMenuItem(selection) = &hit.target else { panic!("expected a pane-menu hit") };
        workspace.echo_finished();
        let index = selection.index(&workspace.pane_menu_items()).unwrap();
        assert_eq!(workspace.pane_menu_pick(Some(index)), Some(PaneMenuAction::SplitDown));
        assert!(workspace.take_effects().is_empty());
        assert_eq!(workspace.layout.tabs().len(), 1);
    }
}
