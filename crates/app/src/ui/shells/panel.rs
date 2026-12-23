//! Rendering the thin read-only shells side panel: header, helper list view,
//! and scrollable monospace log view.

use crate::model::layout::Rect;
use crate::model::shells::{Hit, ShellAction, ShellItem, ShellPanel, View};
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::{Item, Scene, Target, baseline, over};
use crate::ui::text::Face;

/// Draws the shells side panel and returns `(max_scroll, viewport_height)`.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, panel: &ShellPanel, rect: Rect) -> (f32, f32) {
    let k = c.look.ui_size / 13.0;
    let items = w.shells_items_for(&panel.key);
    let header_h = match &panel.view {
        View::List => draw_list_header(c, rect, &items, k),
        View::Log(id) => {
            let item = items.iter().find(|i| &i.terminal == id);
            draw_log_header(c, rect, item, items.len() > 1, k)
        }
    };
    let rule = Rect::new(rect.x, rect.y + header_h, rect.w, 1.0);
    c.s.rect(rule, c.ui().pane_bar_border, 0.0);
    let body = Rect::new(rect.x, rect.y + header_h + 1.0, rect.w, (rect.h - header_h - 1.0).max(0.0));
    c.s.hit_area(body, Target::Shells(Hit::Body), "");
    match &panel.view {
        View::List => draw_list_body(c, &items, body, panel.scroll, k),
        View::Log(id) => draw_log_body(c, LogView { w, panel, terminal: id, body }, k),
    }
}

struct LogView<'a> {
    w: &'a Workspace,
    panel: &'a ShellPanel,
    terminal: &'a yori_client::TerminalId,
    body: Rect,
}

#[derive(Clone, Copy)]
enum PanelIcon {
    Close,
    Back,
    Stop,
}

struct Pill<'a> {
    hit: Hit,
    label: &'a str,
    tooltip: &'a str,
}

fn draw_list_header(c: &mut Canvas, r: Rect, items: &[ShellItem], k: f32) -> f32 {
    let ui = c.ui();
    let (top, left, right, btn, gap) = (14.0 * k, 16.0 * k, 12.0 * k, 28.0 * k, 6.0 * k);
    let (title_h, sub_h) = (20.0 * k, 16.0 * k);
    let by = r.y + top + (title_h + sub_h + 2.0 * k - btn) / 2.0;
    let close_x = r.right() - right - btn;
    icon_button(c, Rect::new(close_x, by, btn, btn), Hit::Close, PanelIcon::Close, "Close shells");
    let mut actions_left = close_x;
    if items.iter().any(|i| i.action == Some(ShellAction::Remove)) {
        let label = "Clear exited";
        let label_t = Type { face: Face::UiMedium, size: 12.0 * k, colour: ui.text };
        let w = c.measure(label_t, label) + 16.0 * k;
        actions_left = close_x - gap - w;
        let pill = Pill { hit: Hit::ClearExited, label, tooltip: "Remove exited shells" };
        pill_button(c, Rect::new(actions_left, by, w, btn), pill, k);
    }
    let text_w = (actions_left - r.x - left - 8.0 * k).max(0.0);
    let title = Type { face: Face::UiSemibold, size: 15.0 * k, colour: ui.text };
    c.fitted(Rect::new(r.x + left, r.y + top, text_w, title_h), title, "Shells");
    let running = items.iter().filter(|i| i.running).count();
    let exited = items.len().saturating_sub(running);
    let sub = if exited == 0 {
        format!("{running} running")
    } else if running == 0 {
        format!("{exited} exited")
    } else {
        format!("{running} running · {exited} exited")
    };
    let sub_t = Type { face: Face::Ui, size: 12.0 * k, colour: ui.label };
    c.fitted(Rect::new(r.x + left, r.y + top + title_h + 2.0 * k, text_w, sub_h), sub_t, &sub);
    top + title_h + 2.0 * k + sub_h + 10.0 * k
}

fn draw_log_header(c: &mut Canvas, r: Rect, item: Option<&ShellItem>, has_back: bool, k: f32) -> f32 {
    let ui = c.ui();
    let (top, left, right, btn, gap) = (14.0 * k, 12.0 * k, 12.0 * k, 28.0 * k, 6.0 * k);
    let (title_h, sub_h) = (20.0 * k, 16.0 * k);
    let by = r.y + top + (title_h + sub_h + 2.0 * k - btn) / 2.0;
    let mut x = r.x + left;
    if has_back {
        icon_button(c, Rect::new(x, by, btn, btn), Hit::Back, PanelIcon::Back, "All shells");
        x += btn + gap;
    }
    let pill_t = Type { face: Face::UiMedium, size: 12.0 * k, colour: ui.text };
    let close_x = r.right() - right - btn;
    icon_button(c, Rect::new(close_x, by, btn, btn), Hit::Close, PanelIcon::Close, "Close shells");
    let open_w = c.measure(pill_t, "Open") + 16.0 * k;
    let open_x = close_x - gap - open_w;
    let open_pill = Pill { hit: Hit::Open, label: "Open", tooltip: "Open shell in a pane" };
    pill_button(c, Rect::new(open_x, by, open_w, btn), open_pill, k);
    let mut actions_left = open_x;
    if let Some(action) = item.and_then(|i| i.action) {
        let (hit, label, tooltip) = match action {
            ShellAction::End => (Hit::EndViewed, "End", "End shell"),
            ShellAction::Remove => (Hit::RemoveViewed, "Remove", "Remove shell"),
        };
        let w = c.measure(pill_t, label) + 16.0 * k;
        actions_left = open_x - gap - w;
        pill_button(c, Rect::new(actions_left, by, w, btn), Pill { hit, label, tooltip }, k);
    }

    let text_w = (actions_left - gap - x).max(0.0);
    let name = item.map_or("Shell", |i| i.name.as_str());
    let title = Type { face: Face::UiSemibold, size: 14.0 * k, colour: ui.text };
    c.fitted(Rect::new(x, r.y + top, text_w, title_h), title, name);
    let sub = item.map_or_else(|| "read-only".to_string(), |i| format!("read-only · {}", i.state_label));
    let sub_t = Type { face: Face::Ui, size: 11.5 * k, colour: ui.label };
    c.fitted(Rect::new(x, r.y + top + title_h + 2.0 * k, text_w, sub_h), sub_t, &sub);
    top + title_h + 2.0 * k + sub_h + 10.0 * k
}

fn draw_list_body(c: &mut Canvas, items: &[ShellItem], body: Rect, scroll: f32, k: f32) -> (f32, f32) {
    let (pad, row_h, gap) = (10.0 * k, 46.0 * k, 6.0 * k);
    let total = pad * 2.0 + items.len() as f32 * row_h + items.len().saturating_sub(1) as f32 * gap;
    let most = (total - body.h).max(0.0);
    let scrolled = scroll.clamp(0.0, most);
    let mut y = body.y + pad - scrolled;
    for (i, item) in items.iter().enumerate() {
        let row = Rect::new(body.x + pad, y, (body.w - 2.0 * pad).max(0.0), row_h);
        y += row_h + gap;
        if row.bottom() <= body.y || row.y >= body.bottom() {
            continue;
        }
        draw_list_row(c, i, item, row, k);
    }
    (most, body.h)
}

fn draw_list_row(c: &mut Canvas, index: usize, item: &ShellItem, row: Rect, k: f32) {
    let ui = c.ui();
    let target = Target::Shells(Hit::Pick(index));
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = if hovered { over(ui.text.with_alpha(0.11), ui.pane) } else { over(ui.text.with_alpha(0.045), ui.pane) };
    c.s.rect(row, fill, 8.0 * k);
    let dot = if item.running { ui.running } else { ui.exited };
    c.s.dot(row.x + 14.0 * k, row.y + row.h / 2.0, 7.0 * k, dot);

    let act_btn = 24.0 * k;
    let state_right =
        if item.action.is_some() { row.right() - 8.0 * k - act_btn - 6.0 * k } else { row.right() - 12.0 * k };
    let state_t = Type { face: Face::Ui, size: 11.5 * k, colour: ui.label };
    let state_w = c.measure(state_t, &item.state_label);
    let state_r = Rect::new(state_right - state_w, row.y, state_w, row.h);
    c.text(state_r, state_t, item.state_label.clone());
    let text_x = row.x + 26.0 * k;
    let text_w = (state_r.x - 8.0 * k - text_x).max(0.0);
    let name_t = Type { face: Face::UiMedium, size: 13.0 * k, colour: ui.text };
    if let Some(sub) = &item.subtitle {
        c.fitted(Rect::new(text_x, row.y + 6.0 * k, text_w, 18.0 * k), name_t, &item.name);
        let sub_t = Type { face: Face::Mono, size: 11.0 * k, colour: ui.label };
        c.fitted(Rect::new(text_x, row.y + 24.0 * k, text_w, 15.0 * k), sub_t, sub);
    } else {
        c.fitted(Rect::new(text_x, row.y, text_w, row.h), name_t, &item.name);
    }
    c.s.hit_area(row, target, format!("Inspect {}", item.name));
    if let Some(action) = item.action {
        let act_r = Rect::new(row.right() - 8.0 * k - act_btn, row.y + (row.h - act_btn) / 2.0, act_btn, act_btn);
        let (hit, icon, tooltip) = match action {
            ShellAction::End => (Hit::EndRow(index), PanelIcon::Stop, format!("End {}", item.name)),
            ShellAction::Remove => (Hit::RemoveRow(index), PanelIcon::Close, format!("Remove {}", item.name)),
        };
        icon_button(c, act_r, hit, icon, &tooltip);
    }
}

fn empty_log_message(log: Option<&crate::model::shells::ShellLog>) -> Option<&str> {
    match log {
        None => Some("Loading output…"),
        Some(l) if !l.loaded => Some("Loading output…"),
        Some(l) if l.error.is_some() => l.error.as_deref(),
        Some(l) if l.lines.is_empty() => Some("No output yet."),
        Some(_) => None,
    }
}

fn draw_log_body(c: &mut Canvas, view: LogView, k: f32) -> (f32, f32) {
    let ui = c.ui();
    let pad = 10.0 * k;
    let inner = view.body.inset(pad, pad, pad, pad);
    let log = view.w.shell_log(&view.panel.key.machine, view.terminal);
    if let Some(msg) = empty_log_message(log) {
        let t = Type { face: Face::Ui, size: 12.0 * k, colour: ui.label };
        c.fitted(Rect::new(inner.x, inner.y, inner.w, 20.0 * k), t, msg);
        return (0.0, view.body.h);
    }
    let lines = &log.expect("checked above").lines;
    let mono_size = (c.look.mono_size * 0.88).clamp(10.0, 14.0);
    let line_h = (mono_size * 1.4).round();
    let total = lines.len() as f32 * line_h;
    let most = (total - inner.h).max(0.0);
    let scrolled = view.panel.scroll.clamp(0.0, most);
    // `scroll == 0.0` anchors the last line at the bottom of the viewport.
    let top_y = if total <= inner.h { inner.y } else { inner.bottom() - total + scrolled };
    let first = ((inner.y - top_y) / line_h).floor().max(0.0) as usize;
    let count = (inner.h / line_h).ceil() as usize + 2;
    let colour = ui.secondary;
    for (idx, line) in lines.iter().enumerate().skip(first).take(count) {
        let y = top_y + idx as f32 * line_h;
        if y + line_h < inner.y || y > inner.bottom() {
            continue;
        }
        let fitted = c.fonts.fit(Face::Mono, mono_size, line, inner.w.max(0.0));
        c.s.items.push(Item::Text {
            x: inner.x,
            baseline: baseline(c.fonts, Face::Mono, mono_size, y, line_h),
            face: Face::Mono,
            size: mono_size,
            spacing: 0.0,
            colour,
            text: fitted.into(),
        });
    }
    (most, view.body.h)
}

fn pill_button(c: &mut Canvas, rect: Rect, pill: Pill, k: f32) {
    let ui = c.ui();
    let target = Target::Shells(pill.hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = if hovered { ui.button_border } else { ui.selected };
    c.s.rect(rect, fill, rect.h / 2.0);
    let t = Type { face: Face::UiMedium, size: 12.0 * k, colour: ui.text };
    let tw = c.measure(t, pill.label);
    c.text(Rect::new(rect.x + (rect.w - tw) / 2.0, rect.y, tw, rect.h), t, pill.label);
    c.s.hit_area(rect, target, pill.tooltip);
}

fn icon_button(c: &mut Canvas, rect: Rect, hit: Hit, icon: PanelIcon, tooltip: &str) {
    let ui = c.ui();
    let target = Target::Shells(hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = if hovered { ui.button_border } else { ui.selected };
    c.s.rect(rect, fill, rect.w / 2.0);
    let (cx, cy, size) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0, rect.w * 0.45);
    match icon {
        PanelIcon::Close => draw_close(c.s, cx, cy, size, ui.text),
        PanelIcon::Back => draw_back(c.s, cx, cy, size, ui.text),
        PanelIcon::Stop => draw_stop(c.s, cx, cy, size, ui.text),
    }
    c.s.hit_area(rect, target, tooltip);
}

fn draw_stop(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: crate::model::theme::Rgba) {
    let side = size * 0.72;
    s.rect(Rect::new(cx - side / 2.0, cy - side / 2.0, side, side), colour, 1.5);
}

fn draw_close(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: crate::model::theme::Rgba) {
    let d = size * 0.42;
    let stroke = (size / 7.5).max(1.4);
    s.line((cx - d, cy - d), (cx + d, cy + d), stroke, colour);
    s.line((cx + d, cy - d), (cx - d, cy + d), stroke, colour);
}

fn draw_back(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: crate::model::theme::Rgba) {
    let d = size * 0.42;
    let stroke = (size / 7.5).max(1.4);
    s.line((cx + d, cy), (cx - d, cy), stroke, colour);
    s.line((cx - d, cy), (cx - d * 0.1, cy - d * 0.8), stroke, colour);
    s.line((cx - d, cy), (cx - d * 0.1, cy + d * 0.8), stroke, colour);
}
