//! Browse-mode folder breadcrumb bar (`Row::FolderNav`) and missing-folder
//! `"Go to ~"` recovery row (`Row::EntryGoHome`).

use super::super::canvas::{Canvas, Type};
use super::super::scene::Target;
use super::super::sidebar_drop::DropHighlight;
use super::super::text::Face;
use super::Editing;
use super::icons::home_icon;
use super::tree_entry::entry_x;
use crate::language::Theirs;
use crate::language::messages::files;
use crate::model::files::{Breadcrumb, FolderNavHit, breadcrumbs, display_folder};
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::workspace::Workspace;
use yori_client::PinId;

const PAD_X: f32 = 6.0;

/// Data needed to draw a Browse-mode breadcrumb path row.
pub(super) struct NavRow<'a> {
    pub machine: &'a MachineId,
    pub pin: Option<PinId>,
    pub current: &'a str,
}

/// Draw the clickable breadcrumb path row.
pub(super) fn nav_row(c: &mut Canvas, w: &Workspace, row: Rect, nav: &NavRow<'_>, e: &Editing) {
    let crumbs_rect = Rect::new(row.x + PAD_X - 3.0, row.y, (row.w - 2.0 * PAD_X + 6.0).max(0.0), row.h);
    draw_breadcrumbs(c, w, crumbs_rect, nav, e);
}

struct CrumbStyle {
    size: f32,
    sep_w: f32,
    ell_w: f32,
}

fn draw_breadcrumbs(c: &mut Canvas, w: &Workspace, rect: Rect, nav: &NavRow<'_>, e: &Editing) {
    if rect.w <= 8.0 {
        return;
    }
    let crumbs = breadcrumbs(nav.current, w.home_of(nav.machine));
    let size = super::super::sidebar::text_size(c.look) * 11.5 / 13.0;
    let style = CrumbStyle {
        size,
        sep_w: c.fonts.measure(Face::Ui, size, "/") + 2.0,
        ell_w: c.fonts.measure(Face::Ui, size, "…") + 6.0,
    };
    let (start_idx, truncated) = fit_from_right(c, &crumbs, &style, rect.w);
    let mut x = rect.x;
    if truncated {
        let up_path = crumbs.get(start_idx.saturating_sub(1)).map(|b| b.path.clone()).unwrap_or_default();
        x = draw_ellipsis(c, Ellipsis { row: rect, x, path: up_path }, &style, nav);
        x = draw_sep(c, rect, x, &style);
    }
    let last_idx = crumbs.len().saturating_sub(1);
    for (idx, crumb) in crumbs.iter().enumerate().skip(start_idx) {
        let prev_is_root = idx > start_idx && crumbs[idx - 1].label == "/";
        if idx > start_idx && !prev_is_root {
            x = draw_sep(c, rect, x, &style);
        }
        let room = (rect.right() - x).max(0.0);
        let seg = CrumbDraw { row: rect, x, room, size: style.size, is_last: idx == last_idx };
        x = draw_crumb(c, seg, crumb, nav, e);
    }
}

/// Choose the earliest breadcrumb index that fits within `max_w` (always
/// keeping at least the last segment). Returns `(start_index, truncated)`.
fn fit_from_right(c: &mut Canvas, crumbs: &[Breadcrumb], style: &CrumbStyle, max_w: f32) -> (usize, bool) {
    if crumbs.is_empty() {
        return (0, false);
    }
    let widths: Vec<f32> = crumbs
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let face = if i + 1 == crumbs.len() { Face::UiSemibold } else { Face::Ui };
            c.fonts.measure(face, style.size, &b.label) + 6.0
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + style.sep_w * (crumbs.len().saturating_sub(1) as f32);
    if total <= max_w {
        return (0, false);
    }
    let mut used = *widths.last().unwrap_or(&0.0);
    let mut start = crumbs.len() - 1;
    while start > 0 {
        let next = widths[start - 1] + style.sep_w;
        let prefix = if start - 1 > 0 { style.ell_w + style.sep_w } else { 0.0 };
        if used + next + prefix > max_w {
            break;
        }
        used += next;
        start -= 1;
    }
    (start, start > 0)
}

struct Ellipsis {
    row: Rect,
    x: f32,
    path: String,
}

fn draw_ellipsis(c: &mut Canvas, ell: Ellipsis, style: &CrumbStyle, nav: &NavRow<'_>) -> f32 {
    let ui = c.ui();
    let hit = Rect::new(ell.x, ell.row.y + 3.0, style.ell_w, ell.row.h - 6.0);
    let target =
        Target::FolderNav(FolderNavHit::Segment { machine: nav.machine.clone(), pin: nav.pin, path: ell.path.clone() });
    let hovered = c.look.hover.as_ref() == Some(&target);
    if hovered {
        c.s.rect(hit, ui.selected, 4.0);
    }
    let colour = if hovered { ui.text } else { ui.label };
    c.text(
        Rect::new(ell.x + 3.0, ell.row.y, 0.0, ell.row.h),
        Type { face: Face::Ui, size: style.size, colour },
        c.look.show(Theirs::name("…")),
    );
    c.s.hit_area(hit, target, c.look.show(Theirs::path(display_folder(&ell.path))));
    ell.x + style.ell_w
}

fn draw_sep(c: &mut Canvas, row: Rect, x: f32, style: &CrumbStyle) -> f32 {
    let set = Type { face: Face::Ui, size: style.size, colour: c.ui().muted };
    c.text(Rect::new(x + 1.0, row.y, 0.0, row.h), set, c.look.show(Theirs::name("/")));
    x + style.sep_w
}

struct CrumbDraw {
    row: Rect,
    x: f32,
    room: f32,
    size: f32,
    is_last: bool,
}

fn draw_crumb(c: &mut Canvas, seg: CrumbDraw, crumb: &Breadcrumb, nav: &NavRow<'_>, e: &Editing) -> f32 {
    let ui = c.ui();
    let face = if seg.is_last { Face::UiSemibold } else { Face::Ui };
    let target = Target::FolderNav(FolderNavHit::Segment {
        machine: nav.machine.clone(),
        pin: nav.pin,
        path: crumb.path.clone(),
    });
    let hovered = !seg.is_last && c.look.hover.as_ref() == Some(&target);
    let drop_on = is_nav_drop(e, nav.machine, nav.pin, &crumb.path);
    let fitted = c.fit(Type { face, size: seg.size, colour: ui.text }, &crumb.label, (seg.room - 6.0).max(0.0));
    let w = (c.fonts.measure(face, seg.size, &fitted) + 6.0).min(seg.room);
    let hit = Rect::new(seg.x, seg.row.y + 3.0, w, seg.row.h - 6.0);
    if drop_on {
        c.s.boxed(hit, ui.selected.with_alpha(0.8), ui.accent, 1.0, 4.0);
    } else if hovered {
        c.s.rect(hit, ui.selected, 4.0);
    }
    let colour = if seg.is_last || hovered { ui.text } else { ui.label };
    c.text(
        Rect::new(seg.x + 3.0, seg.row.y, 0.0, seg.row.h),
        Type { face, size: seg.size, colour },
        c.look.show(Theirs::name(fitted)),
    );
    c.s.hit_area(hit, target, c.look.show(Theirs::path(display_folder(&crumb.path))));
    seg.x + w
}

fn is_nav_drop(e: &Editing, machine: &MachineId, pin: Option<PinId>, path: &str) -> bool {
    e.drop_highlight.is_some_and(|h| {
        matches!(h, DropHighlight::FolderNav { machine: m, pin: p, path: target }
            if m == machine && *p == pin && target == path)
    })
}

/// Draw the clickable `"Go to ~"` recovery row under a missing folder.
pub(super) fn go_home_row(c: &mut Canvas, row: Rect, machine: &MachineId, pin: Option<PinId>, depth: usize) {
    let ui = c.ui();
    let size = super::super::sidebar::text_size(c.look) * 11.5 / 13.0;
    let label = c.look.show(files::go_to_home());
    let tw = c.fonts.measure(Face::UiMedium, size, label.text());
    let x = entry_x(row, depth) + 12.0;
    let pill = Rect::new(x, row.y + (row.h - 22.0) / 2.0, (tw + 26.0).min((row.right() - x - 4.0).max(0.0)), 22.0);
    let target = Target::FolderNav(FolderNavHit::GoHome { machine: machine.clone(), pin });
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = if hovered { ui.selected } else { ui.accent.with_alpha(0.12) };
    c.s.rect(pill, fill, 5.0);
    home_icon(c.s, pill.x + 6.0, pill.y + (pill.h - 11.0) / 2.0, 11.0, ui.accent);
    let set = Type { face: Face::UiMedium, size, colour: ui.accent };
    c.text(Rect::new(pill.x + 20.0, pill.y, 0.0, pill.h), set, label.clone());
    c.s.hit_area(pill, target, label);
}
