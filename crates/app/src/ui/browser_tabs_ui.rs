//! Compact in-pane browser tab strip drawn above the navigation toolbar for
//! `Browse` and `Agent` panes (`[ Tab 1 × ] [ Tab 2 × ] [ + ]`).

use super::browser::{GAP, PAD};
use super::canvas::Canvas;
use super::panebar::icons::cross;
use super::scene::{Item, Scene, Target, baseline, over};
use super::text::Face;
use crate::language::Theirs;
use crate::language::messages::browser as words;
use crate::model::browser::{BrowserId, BrowserPane, BrowserTab, Hit};
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;

const ADD_BTN: f32 = 22.0;
const CLOSE_BTN: f32 = 16.0;
const MIN_TAB_W: f32 = 48.0;
const MAX_TAB_W: f32 = 180.0;

struct TabPill {
    rect: Rect,
    active: bool,
    show_close: bool,
}

/// Draw the in-pane browser tab strip inside `bar`.
pub(super) fn draw_tab_strip(c: &mut Canvas, b: &BrowserPane, bar: Rect) {
    let ui = c.ui();
    c.s.rect(bar, over(ui.text.with_alpha(0.03), ui.pane), 0.0);
    c.s.rect(Rect::new(bar.x, bar.bottom(), bar.w, 1.0), ui.pane_bar_border, 0.0);

    let count = b.tabs.len().max(1) as f32;
    let avail = (bar.w - PAD * 2.0 - ADD_BTN - GAP).max(0.0);
    let raw_w = (avail - GAP * (count - 1.0)) / count;
    let tab_w = if raw_w >= MIN_TAB_W { raw_w.min(MAX_TAB_W) } else { raw_w.max(24.0) };
    let show_close = b.tabs.len() > 1 && tab_w >= 44.0;

    let mut x = bar.x + PAD;
    for (idx, tab) in b.tabs.iter().enumerate() {
        let pill = TabPill {
            rect: Rect::new(x, bar.y + 3.0, tab_w, (bar.h - 6.0).max(16.0)),
            active: idx == b.active,
            show_close,
        };
        draw_tab_pill(c, b, tab, pill);
        x += tab_w + GAP;
    }

    let cy = bar.y + bar.h / 2.0;
    draw_add_btn(c, b.pane, Rect::new(x, cy - ADD_BTN / 2.0, ADD_BTN, ADD_BTN));
}

fn draw_tab_pill(c: &mut Canvas, b: &BrowserPane, tab: &BrowserTab, pill: TabPill) {
    let ui = c.ui();
    let select_target = Target::Browser(Hit::TabSelect(b.pane, tab.id));
    let close_target = Target::Browser(Hit::TabClose(b.pane, tab.id));
    let hovered = matches!(c.look.hover.as_ref(), Some(t) if *t == select_target || *t == close_target);

    if pill.active {
        c.s.boxed(pill.rect, ui.pane, ui.pane_bar_border, 1.0, 6.0);
    } else if hovered {
        c.s.rect(pill.rect, over(ui.text.with_alpha(0.07), ui.pane), 6.0);
    }

    let title = c.look.show(Theirs::name(tab.display_title(&b.mode)));
    c.s.hit_area(pill.rect, select_target, title.clone());

    let pad_right = if pill.show_close { CLOSE_BTN + 6.0 } else { 8.0 };
    let text_w = (pill.rect.w - pad_right - 8.0).max(0.0);
    let (face, colour) = if pill.active { (Face::UiSemibold, ui.text) } else { (Face::Ui, ui.secondary) };
    let size = c.look.ui_size * 11.5 / 13.0;
    let fitted = c.fonts.fit_shown(face, size, title, text_w);
    c.s.items.push(Item::Text {
        x: pill.rect.x + 8.0,
        baseline: baseline(c.fonts, face, size, pill.rect.y, pill.rect.h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: fitted,
    });

    if pill.show_close && (pill.active || hovered) {
        draw_tab_close_btn(c, b.pane, tab.id, pill.rect);
    }
}

fn draw_tab_close_btn(c: &mut Canvas, pane: PaneId, tab_id: BrowserId, pill: Rect) {
    let ui = c.ui();
    let target = Target::Browser(Hit::TabClose(pane, tab_id));
    let hovered = c.look.hover.as_ref() == Some(&target);
    let at = Rect::new(pill.right() - CLOSE_BTN - 4.0, pill.y + (pill.h - CLOSE_BTN) / 2.0, CLOSE_BTN, CLOSE_BTN);
    if hovered {
        c.s.rect(at, over(ui.text.with_alpha(0.14), ui.pane), CLOSE_BTN / 2.0);
    }
    let colour = if hovered { ui.pane_bar_title } else { ui.pane_bar_action };
    cross(c.s, at.x + at.w / 2.0, at.y + at.h / 2.0, 8.5, colour);
    c.s.hit_area(at, target, c.look.show(words::close_tab()));
}

fn draw_add_btn(c: &mut Canvas, pane: PaneId, at: Rect) {
    let ui = c.ui();
    let target = Target::Browser(Hit::TabNew(pane));
    let hovered = c.look.hover.as_ref() == Some(&target);
    if hovered {
        c.s.rect(at, over(ui.text.with_alpha(0.12), ui.pane), ADD_BTN / 2.0);
    }
    let colour = if hovered { ui.pane_bar_title } else { ui.pane_bar_action };
    plus_icon(c.s, at.x + at.w / 2.0, at.y + at.h / 2.0, 10.0, colour);
    c.s.hit_area(at, target, c.look.show(words::new_tab()));
}

fn plus_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let half = size * 0.5;
    let stroke = 1.4;
    s.line((cx - half, cy), (cx + half, cy), stroke, colour);
    s.line((cx, cy - half), (cx, cy + half), stroke, colour);
}
