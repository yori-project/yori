//! Drawing the git menu from `model::git_menu`: under
//! the changes view's "⋯" button, in the pane menu's look (`panemenu.rs`): the
//! dialog's fill and border at radius 10, 30 px rows, a dimmed row in the muted
//! colour with its reason as its tooltip. A submenu's row has an arrow at the
//! right, and its submenu opens beside it (on the other side where the window
//! has no room).

use super::canvas::{Canvas, Type};
use super::panemenu::{DIVIDER, EDGE, PAD, ROW, WIDTH};
use super::scene::{Look, Scene, Target};
use super::text::{Face, Fonts};
use crate::model::changes::{Hit as ViewHit, View};
use crate::model::git_actions::{Hit as HeaderHit, Over};
use crate::model::git_menu::navigation::GitMenu;
use crate::model::git_menu::{self, Entry, Hit, Row};
use crate::model::layout::{PaneId, Rect};
use crate::model::workspace::Workspace;

/// The menus that open over the panes, at most one at a time: the pane
/// menu at the pointer that opened it, or the git menu (or its picker)
/// over the focused changes view, which then has no cursor to show.
pub(super) fn menus_over_panes(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    if let Some(menu) = &w.win().pane_menu {
        super::panemenu::draw(s, w, menu, look, fonts);
    }
    if let Some(menu) = &w.win().sidebar_menu {
        super::sidebar_menu::draw(s, w, menu, look, fonts);
    }
    if let Some((pane, over)) = w.git_over()
        && let Some(view) = w.changes.get(&pane)
    {
        draw_over(&mut Canvas { s, look, fonts }, pane, view, over);
        s.cursor = None;
    }
}

/// Draw what is open over `view` (the changes view in `pane`), with its
/// hits on top: the git menu under its "⋯" button, or a picker under the
/// branch button. A click outside closes it.
fn draw_over(c: &mut Canvas, pane: PaneId, view: &View, over: &Over) {
    let (ww, wh) = c.s.size;
    let anchor = |s: &Scene, hit: ViewHit| {
        let target = Target::Changes(pane, hit);
        s.hits.iter().find(|h| h.target == target).map_or(Rect::new(EDGE, EDGE, 0.0, 0.0), |h| h.rect)
    };
    c.s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::GitMenu(Hit::Outside));
    match over {
        Over::Menu(menu) => {
            let button = anchor(c.s, ViewHit::Actions(HeaderHit::Menu));
            draw_menu(c, view, menu, button);
        }
        Over::Picker(picker) => {
            let button = anchor(c.s, ViewHit::Branch);
            super::gitpicker::draw(c, picker, button);
        }
    }
}

/// Left of a row's words.
const BEFORE_WORDS: f32 = 10.0;
/// Right of a row's words, where a submenu's arrow goes.
const AFTER_WORDS: f32 = 26.0;

/// A card's width for `rows`: the pane menu's, or what their words need, as
/// far as the window goes.
fn width(c: &mut Canvas, rows: &[Row]) -> f32 {
    let labels = rows.iter().map(|row| c.look.show(row.label.clone()));
    let widest = labels.map(|label| c.fonts.measure(Face::Ui, c.look.ui_size, label.text())).fold(0.0, f32::max);
    (widest.ceil() + BEFORE_WORDS + AFTER_WORDS + 2.0 * PAD).max(WIDTH).min(c.s.size.0 - 2.0 * EDGE)
}

/// A card's height for `rows`.
fn height(rows: &[Row]) -> f32 {
    let dividers = rows.iter().filter(|r| r.divided).count();
    PAD + rows.len() as f32 * ROW + dividers as f32 * DIVIDER + PAD
}

/// The menu under `button`, and its open submenu beside its row.
fn draw_menu(c: &mut Canvas, view: &View, menu: &GitMenu, button: Rect) {
    let (ww, wh) = c.s.size;
    let rows = git_menu::top(view);
    let (w, h) = (width(c, &rows), height(&rows));
    let x = button.x.min(ww - w - EDGE).max(EDGE);
    let below = button.bottom() + 4.0;
    let y = if below + h + EDGE <= wh { below } else { (button.y - 4.0 - h).max(EDGE) };
    let card = Rect::new(x.round(), y.round(), w, h);
    let tops = draw_card(c, card, &Level { rows: &rows, sub: false, selected: menu.selected });
    let Some((sub, selected)) = menu.open else { return };
    let Some(at) = rows.iter().position(|r| r.entry == Entry::Open(sub)) else { return };
    let rows = git_menu::sub(view, sub);
    let (w, h) = (width(c, &rows), height(&rows));
    let right = card.right() + 2.0;
    let x = if right + w + EDGE <= ww { right } else { (card.x - 2.0 - w).max(EDGE) };
    let y = (tops[at] - PAD).min(wh - h - EDGE).max(EDGE);
    draw_card(c, Rect::new(x.round(), y.round(), w, h), &Level { rows: &rows, sub: true, selected });
}

/// One card's rows: the menu's own, or the open submenu's.
struct Level<'a> {
    rows: &'a [Row],
    /// It is the submenu.
    sub: bool,
    /// The row the keys are on.
    selected: Option<usize>,
}

/// One card of rows. Where each row's top is.
fn draw_card(c: &mut Canvas, card: Rect, level: &Level) -> Vec<f32> {
    let ui = c.ui();
    c.s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 10.0);
    c.s.unnamed_area(card, Target::GitMenu(Hit::Card));
    let mut y = card.y + PAD;
    let mut tops = Vec::with_capacity(level.rows.len());
    for (index, row) in level.rows.iter().enumerate() {
        if row.divided {
            let mid = (y + DIVIDER / 2.0).round();
            c.s.rect(Rect::new(card.x + PAD + 6.0, mid, card.w - 2.0 * PAD - 12.0, 1.0), ui.dialog_border, 0.0);
            y += DIVIDER;
        }
        tops.push(y);
        let rect = Rect::new(card.x + PAD, y, card.w - 2.0 * PAD, ROW);
        let target = Target::GitMenu(Hit::Row { sub: level.sub, index, dimmed: row.reason.is_some() });
        draw_row(c, rect, row, level.selected == Some(index), target);
        y += ROW;
    }
    tops
}

/// One row in `rect`: lit when the keys (`on`) or the pointer are on it,
/// muted when dimmed, with an arrow if it opens a submenu.
fn draw_row(c: &mut Canvas, rect: Rect, row: &Row, on: bool, target: Target) {
    let ui = c.ui();
    let dimmed = row.reason.is_some();
    let hovered = c.look.hover.as_ref() == Some(&target);
    let lit = !dimmed && (on || hovered);
    if lit {
        c.s.rect(rect, if on { ui.selected } else { ui.selected.with_alpha(0.6) }, 7.0);
    }
    let colour = match (dimmed, lit) {
        (true, _) => ui.muted.with_alpha(0.6),
        (false, true) => ui.text,
        (false, false) => ui.secondary,
    };
    if matches!(row.entry, Entry::Open(_)) {
        let (x, cy) = (rect.right() - 14.0, rect.y + ROW / 2.0);
        let arrow = if dimmed { colour } else { ui.label };
        c.s.line((x - 4.0, cy - 4.0), (x, cy), 1.4, arrow);
        c.s.line((x, cy), (x - 4.0, cy + 4.0), 1.4, arrow);
    }
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour };
    let label = c.look.show(row.label.clone());
    let label = c.fonts.fit_shown(set.face, set.size, label, (rect.w - BEFORE_WORDS - AFTER_WORDS).max(0.0));
    c.text(rect.inset(0.0, 0.0, 0.0, BEFORE_WORDS), set, label);
    // A dimmed row's name is why: its tooltip.
    c.s.hit_area(rect, target, c.look.show(row.reason.clone().unwrap_or_else(|| row.name().into())));
}
