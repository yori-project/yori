//! The panel beside a surface's list: what can be added, the form of the entry
//! selected, or that of a new action; and while an entry is dragged, where it
//! is let go to take it off the list.

mod form;
mod icons;
pub(super) mod library;

use super::controls::{SQUARE, Shades, centred, clipped, cross, dashed, hit, set, square, text};
use super::drag::{QuickDrag, Verdict};
use super::{AROUND_PANEL, Hit, Page};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Landing, Subject};
use crate::ui::canvas::Canvas;
use crate::ui::scene::Scene;
use crate::ui::text::Face;

/// Between the panel's edge and what is in it.
const PAD: f32 = 14.0;
/// The panel's title and its close button.
const HEAD: f32 = 38.0;
/// The least of the panel shown, however little room the window has.
const LEAST: f32 = 260.0;

/// The parts of what the panel shows: what stays at its top and its foot, and
/// what scrolls between them.
#[derive(Clone, Copy)]
struct Parts {
    top: f32,
    body: f32,
    foot: f32,
}

impl Parts {
    fn whole(self) -> f32 {
        PAD + HEAD + self.top + self.body + self.foot
    }
}

/// Draw the panel at `at`'s top, beside the list; it stays in view while the
/// list scrolls, and what is in it scrolls where it is taller. Where it ends
/// when all of it is in view.
pub(super) fn draw_beside(c: &mut Canvas, page: Page, at: Rect) -> f32 {
    let parts = measure(c, page, at.w);
    let (view, most) = (page.view, (page.view.h - 2.0 * AROUND_PANEL).max(LEAST));
    let top = at.y.max(view.y + AROUND_PANEL);
    let height = parts.whole().min((view.bottom() - AROUND_PANEL - top).max(LEAST));
    let panel = Rect { y: top, h: height, ..at };
    c.s.unnamed_area(panel, super::Target::QuickActionsSettings(Hit::PanelBody));
    frame(c, panel);
    let removes = page.drag.filter(|d| d.lifted.row().is_some());
    match removes {
        Some(drag) => bin(c, page, drag, panel),
        None => contents(c, page, panel, parts),
    }
    if let Some(drawn) = &mut c.s.quick_actions {
        drawn.panel = Some(panel);
    }
    at.y + parts.whole().min(most)
}

/// Draw the panel in the place of the list, all of it: where it ends.
pub(super) fn draw_over_list(c: &mut Canvas, page: Page, at: Rect) -> f32 {
    let parts = measure(c, page, at.w);
    let panel = Rect { h: parts.whole(), ..at };
    frame(c, panel);
    contents(c, page, panel, parts);
    panel.bottom()
}

fn frame(c: &mut Canvas, panel: Rect) {
    let ui = c.ui();
    c.s.boxed(panel, Shades::of(ui).well, ui.border, 1.0, 14.0);
}

fn measure(c: &mut Canvas, page: Page, width: f32) -> Parts {
    let mut measured = Scene::default();
    let mut scratch = Canvas { s: &mut measured, look: c.look, fonts: c.fonts };
    let inner = Rect::new(0.0, 0.0, width - 2.0 * PAD, 0.0);
    let library = shows_library(page);
    Parts {
        top: if library { library::SEARCH } else { 0.0 },
        body: body(&mut scratch, page, inner) + PAD,
        foot: if library { library::FOOT } else { 0.0 },
    }
}

fn shows_library(page: Page) -> bool {
    page.w.quick_actions.draft.is_none()
}

fn contents(c: &mut Canvas, page: Page, panel: Rect, parts: Parts) {
    let inner = Rect::new(panel.x + PAD, panel.y + PAD, panel.w - 2.0 * PAD, 0.0);
    head(c, page, inner);
    let top = inner.y + HEAD;
    if shows_library(page) {
        library::search(c, page.w, Rect { y: top, ..inner });
        library::foot(c, Rect { y: panel.bottom() - parts.foot, ..inner });
    }
    let view = Rect::new(panel.x + 2.0, top + parts.top, panel.w - 4.0, panel.bottom() - parts.foot - top - parts.top);
    let most = (parts.body - view.h).max(0.0);
    let scroll = page.w.quick_actions.panel_scroll.clamp(0.0, most);
    clipped(c, view, |c| body(c, page, Rect { y: view.y - scroll, ..inner }));
    if most > 0.0 {
        let thumb = (view.h * view.h / parts.body).max(24.0);
        let y = view.y + (view.h - thumb) * scroll / most;
        c.s.rect(Rect::new(panel.right() - 6.0, y, 3.0, thumb), Shades::of(c.ui()).edge, 1.5);
    }
    if let Some(drawn) = &mut c.s.quick_actions {
        drawn.panel_scroll = (scroll, most);
    }
}

fn body(c: &mut Canvas, page: Page, at: Rect) -> f32 {
    match &page.w.quick_actions.draft {
        Some(draft) => form::draw(c, page.w, draft, at) - at.y,
        None => library::draw(c, page, at) - at.y,
    }
}

fn head(c: &mut Canvas, page: Page, at: Rect) {
    let read = &page.w.quick_actions;
    let set = set(c, Face::UiSemibold, 15.0, c.ui().text);
    text(c, Rect::new(at.x, at.y, at.w - SQUARE - 6.0, SQUARE), set, &title(page));
    if read.draft.is_some() || read.panel_open {
        square(c, Rect::new(at.right() - SQUARE + 6.0, at.y, SQUARE, SQUARE), Hit::Close, "Close the panel", cross);
    }
}

fn title(page: Page) -> String {
    let read = &page.w.quick_actions;
    let group = |handle: &String| read.file.place_name(read.surface, Some(handle));
    let Some(draft) = &read.draft else {
        return read.adding_to.as_ref().map_or_else(|| "Add an action".into(), |g| format!("Add to {}", group(g)));
    };
    if let Subject::New { .. } = draft.subject {
        return "New action".into();
    }
    if draft.does.is_group() {
        return "Group".into();
    }
    let parent = read.selected.as_ref().and_then(|row| row.parent.as_ref());
    parent.map_or_else(|| "Action".into(), |g| format!("In {}", group(g)))
}

/// Where a dragged entry is let go to take it off its list.
fn bin(c: &mut Canvas, page: Page, drag: &QuickDrag, panel: Rect) {
    let ui = c.ui();
    let hot = matches!(drag.verdict(), Verdict::Goes(aim) if aim.landing == Landing::Away);
    let colour = if hot { ui.needs_you_text } else { ui.muted };
    if hot {
        c.s.rect(panel, ui.needs_you_text.with_alpha(0.07), 14.0);
    }
    dashed(c, panel, if hot { colour } else { Shades::of(ui).edge });
    let middle = panel.y + panel.h / 2.0;
    cross(c, panel.x + panel.w / 2.0, middle - 16.0, colour);
    let read = &page.w.quick_actions;
    let parent = drag.lifted.row().and_then(|r| r.parent.as_deref());
    let set = set(c, Face::UiMedium, 13.0, colour);
    let words = format!("Drop to remove from {}", read.file.place_name(read.surface, parent));
    let at = Rect::new(panel.x + PAD, middle, panel.w - 2.0 * PAD, 22.0);
    centred(c, at, set, &words);
    hit(c, panel, Hit::PanelBody, words);
}
