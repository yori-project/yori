//! Live preview strip in Settings → Quick actions: renders the active surface
//! using the real drawing helpers with the open draft overlaid and NO hit areas.

use super::{CARD_RADIUS, PAD, draw_section_label, fitted_text, shown_text};
use crate::model::layout::Rect;
use crate::model::quick_actions::Surface;
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{QuickButton, inline_cap, split_inline};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::panebar::icons::{cross, split_icon};
use crate::ui::quick_actions::draw_action_look;
use crate::ui::quick_actions_group::{draw_caret_down, draw_chevron_right};
use crate::ui::scene::over;
use crate::ui::text::Face;

/// Draw the live preview strip for the currently selected surface; returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let surface = w.quick_actions.surface;
    let buttons = w.preview_quick_buttons(surface);
    let height = match surface {
        Surface::NewTabMenu => 48.0 + (buttons.len().min(6) as f32 * 26.0) + 34.0,
        _ => 78.0,
    };
    let card = Rect::new(column.x, column.y, column.w, height);
    let ui = c.ui();
    c.s.boxed(card, ui.field, ui.border, 1.0, CARD_RADIUS);
    let inner_y = draw_section_label(
        c,
        &format!("Live preview · {}", surface.label()),
        card.x + PAD,
        card.y + 10.0,
        card.w - 2.0 * PAD,
    );
    let strip = Rect::new(card.x + PAD, inner_y, card.w - 2.0 * PAD, card.bottom() - inner_y - 10.0);
    match surface {
        Surface::TopBar => draw_top_bar_preview(c, &buttons, strip),
        Surface::PaneBar => draw_pane_bar_preview(c, &buttons, strip),
        Surface::Pin | Surface::Folder | Surface::File => draw_sidebar_preview(c, w, surface, &buttons, strip),
        Surface::NewTabMenu => draw_new_tab_preview(c, &buttons, strip),
    }
    card.bottom()
}

fn draw_top_bar_preview(c: &mut Canvas, buttons: &[QuickButton], at: Rect) {
    let ui = c.ui();
    let bar = Rect::new(at.x, at.y, at.w, 34.0);
    c.s.boxed(bar, ui.pane, ui.border, 1.0, 9.0);
    let tab = Rect::new(bar.x + 6.0, bar.y + 4.0, 108.0, 26.0);
    c.s.rect(tab, over(ui.text.with_alpha(0.08), ui.pane), 7.0);
    let tab_t = Type { face: Face::UiMedium, size: c.look.ui_size * 11.5 / 13.0, colour: ui.text };
    c.text(Rect::new(tab.x + 10.0, tab.y, tab.w - 16.0, tab.h), tab_t, shown_text(c, "yori · shell"));
    let plus_t = Type { face: Face::Ui, size: c.look.ui_size * 14.0 / 13.0, colour: ui.muted };
    c.text(Rect::new(tab.right() + 8.0, bar.y, 14.0, bar.h), plus_t, shown_text(c, "+"));

    let jump_w = 54.0;
    let jump = Rect::new(bar.right() - 6.0 - jump_w, bar.y + 4.0, jump_w, 26.0);
    c.s.boxed(jump, over(ui.text.with_alpha(0.03), ui.pane), ui.border, 1.0, 7.0);
    let jt = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: ui.muted };
    c.text(Rect::new(jump.x + 12.0, jump.y, jump.w - 14.0, jump.h), jt, shown_text(c, "⌘K"));
    if buttons.is_empty() {
        return;
    }
    let widths: Vec<f32> = buttons.iter().map(|b| top_bar_preview_width(c, b)).collect();
    let max_w = (jump.x - 8.0 - (tab.right() + 28.0)).max(0.0);
    let cluster_w = (widths.iter().sum::<f32>() + 8.0).min(max_w);
    if cluster_w < 28.0 {
        return;
    }
    let cluster = Rect::new(jump.x - 8.0 - cluster_w, bar.y + 4.0, cluster_w, 26.0);
    c.s.boxed(cluster, over(ui.text.with_alpha(0.04), ui.pane), ui.accent.with_alpha(0.4), 1.0, 7.0);
    let mut x = cluster.x + 4.0;
    for (b, w) in buttons.iter().zip(widths) {
        if x + w > cluster.right() - 2.0 {
            break;
        }
        draw_top_bar_preview_item(c, b, Rect::new(x, cluster.y + 1.0, w, 24.0));
        x += w;
    }
}

fn top_bar_preview_width(c: &mut Canvas, b: &QuickButton) -> f32 {
    if !b.does.is_group() {
        return 24.0;
    }
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().text };
    (6.0 + 13.0 + 4.0 + c.measure(set, &b.name).min(76.0) + 14.0).ceil()
}

fn draw_top_bar_preview_item(c: &mut Canvas, b: &QuickButton, at: Rect) {
    let icon = Rect::new(at.x + 4.0, at.y + 5.0, 13.0, 13.0);
    draw_action_look(c, &b.look, icon, false);
    if b.does.is_group() {
        let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().text };
        fitted_text(
            c,
            Rect::new(icon.right() + 4.0, at.y, (at.right() - 12.0 - icon.right() - 4.0).max(0.0), at.h),
            set,
            &b.name,
        );
        draw_caret_down(c.s, at.right() - 6.0, at.y + at.h / 2.0, c.ui().label);
    }
}

fn draw_pane_bar_preview(c: &mut Canvas, buttons: &[QuickButton], at: Rect) {
    let ui = c.ui();
    let bar = Rect::new(at.x, at.y, at.w, 34.0);
    c.s.boxed(bar, ui.pane, ui.pane_bar_border, 1.0, 9.0);
    let title = Type { face: Face::UiSemibold, size: c.look.ui_size * 12.0 / 13.0, colour: ui.pane_bar_title };
    c.text(Rect::new(bar.x + 12.0, bar.y, 140.0, bar.h), title, shown_text(c, "shell · ~/project"));
    let btn = 24.0;
    let total_w: f32 = buttons.iter().map(|b| if b.does.is_group() { 30.0 } else { btn }).sum();
    let quick_w = if buttons.is_empty() { 0.0 } else { total_w + 9.0 };
    let track_w = (2.0 * btn + quick_w + 4.0).min(bar.w - 110.0);
    let track = Rect::new(bar.right() - 8.0 - track_w, bar.y + 3.0, track_w, 28.0);
    c.s.rect(track, over(ui.text.with_alpha(0.045), ui.pane), 14.0);
    let mid = track.y + track.h / 2.0;
    cross(c.s, track.right() - 14.0, mid, 11.0, ui.pane_bar_action);
    split_icon(c.s, track.right() - 38.0, mid, 11.0, ui.pane_bar_action);
    if buttons.is_empty() {
        return;
    }
    let div_x = track.right() - 52.0;
    c.s.rect(Rect::new(div_x, mid - 7.0, 1.0, 14.0), ui.border, 0.0);
    let mut x = div_x - 4.0 - total_w;
    for b in buttons {
        let bw = if b.does.is_group() { 30.0 } else { btn };
        if x >= track.x + 2.0 {
            let icon = Rect::new(x + 4.0, mid - 7.5, 15.0, 15.0);
            draw_action_look(c, &b.look, icon, false);
            if b.does.is_group() {
                draw_caret_down(c.s, x + bw - 5.5, mid, ui.pane_bar_action);
            }
        }
        x += bw;
    }
}

fn draw_sidebar_preview(c: &mut Canvas, w: &Workspace, surface: Surface, buttons: &[QuickButton], at: Rect) {
    let ui = c.ui();
    let sw = w.sidebar_shown().width().unwrap_or(w.win().sidebar_width).clamp(180.0, at.w);
    let row = Rect::new(at.x, at.y + 2.0, sw, 30.0);
    c.s.rect(row, ui.selected.with_alpha(0.8), 8.0);
    let sample = match surface {
        Surface::Pin => "api",
        Surface::Folder => "src",
        _ => "main.rs",
    };
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour: ui.text };
    c.text(Rect::new(row.x + 10.0, row.y, 120.0, row.h), set, shown_text(c, sample));
    let (inline, overflow) = split_inline(buttons.to_vec(), inline_cap(sw));
    let count = inline.len() + usize::from(!overflow.is_empty());
    let mut x = row.right() - 4.0 - count as f32 * 24.0;
    for b in &inline {
        let icon = Rect::new(x + 4.0, row.y + 8.0, 14.0, 14.0);
        draw_action_look(c, &b.look, icon, false);
        if b.does.is_group() {
            draw_caret_down(c.s, x + 20.0, row.y + 22.0, ui.secondary);
        }
        x += 24.0;
    }
    if !overflow.is_empty() {
        for dx in [-4.0, 0.0, 4.0] {
            c.s.dot(x + 11.0 + dx, row.y + row.h / 2.0, 2.2, ui.muted);
        }
    }
}

fn draw_new_tab_preview(c: &mut Canvas, buttons: &[QuickButton], at: Rect) {
    let ui = c.ui();
    let width = at.w.min(280.0);
    let card = Rect::new(at.x, at.y, width, at.h);
    c.s.boxed(card, ui.dialog, ui.border, 1.0, 10.0);
    let mut y = card.y + 6.0;
    let small = Type { face: Face::UiSemibold, size: c.look.ui_size * 10.5 / 13.0, colour: ui.label };
    if !buttons.is_empty() {
        c.text(Rect::new(card.x + 10.0, y, card.w - 20.0, 16.0), small, shown_text(c, "QUICK ACTIONS"));
        y += 18.0;
        let mut digit = 1usize;
        for b in buttons.iter().take(6) {
            let icon = Rect::new(card.x + 10.0, y + 5.0, 14.0, 14.0);
            draw_action_look(c, &b.look, icon, false);
            let name = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: ui.text };
            fitted_text(c, Rect::new(card.x + 30.0, y, card.w - 60.0, 24.0), name, &b.name);
            if b.does.is_group() {
                draw_chevron_right(c.s, card.right() - 16.0, y + 12.0, ui.muted);
            } else {
                let num = Type { face: Face::Mono, size: c.look.ui_size * 11.0 / 13.0, colour: ui.muted };
                c.text(Rect::new(card.right() - 24.0, y, 16.0, 24.0), num, shown_text(c, format!("{digit}")));
                digit += 1;
            }
            y += 26.0;
        }
    }
    let term = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: ui.secondary };
    c.text(Rect::new(card.x + 10.0, y, card.w - 20.0, 24.0), term, shown_text(c, "Terminal"));
}
