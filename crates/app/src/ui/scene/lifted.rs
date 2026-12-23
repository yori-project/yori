//! A pane or a tab being dragged, drawn lifted over everything at the
//! pointer. Its own module as what a drag draws.

use super::icons::mark;
use super::item::Item;
use super::strip_drag::StripDrag;
use super::{Look, Scene, TAB_MARK, baseline, over, size};
use crate::language::Said;
use crate::model::layout::{PaneId, Rect};
use crate::model::workspace::Workspace;
use crate::ui::text::{Face, Fonts};

/// A pane being dragged by its bar: dimmed to half strength in its place, the
/// part of the pane it would be dropped on that it would take, and a tab of its
/// icon and title at the pointer, over everything.
pub(super) fn lifted_pane(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, rects: &[(PaneId, Rect)]) {
    let Some(StripDrag::Pane { pane, at, onto, .. }) = look.dragging else { return };
    let Some(p) = w.panes.get(&pane) else { return };
    let ui = &look.theme.ui;
    let radius = look.theme.pane.radius;
    if let Some((_, r)) = rects.iter().find(|(id, _)| *id == pane) {
        s.rect(*r, ui.window.with_alpha(0.5), radius);
    }
    if let Some((onto, side)) = onto
        && let Some((_, r)) = rects.iter().find(|(id, _)| *id == onto)
    {
        let area = crate::model::layout::drop_area(r.inset(3.0, 3.0, 3.0, 3.0), side);
        s.boxed(area, ui.accent.with_alpha(0.16), ui.accent.with_alpha(0.75), 2.0, radius);
    }
    let bar = crate::model::panebar::bar(w, p);
    let title = p.shown_title();
    chip(s, look, fonts, (at.0 - 14.0, at.1 - size::TAB / 2.0), &title, |s, fonts, mid_x, mid_y| {
        crate::ui::panebar::program_icon(s, fonts, look, &bar, mid_x - TAB_MARK / 2.0, mid_y);
    });
}

/// A tab dragged out of the strip: it follows the pointer
/// anywhere in the window, over everything, as a lifted tab.
pub(super) fn lifted_tab_out(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(StripDrag::Tab { tab, grab, out: Some(at), foreign: false, .. }) = look.dragging else { return };
    let title = w.tab_title(tab);
    let mark = w.tab_mark(tab).map(|(_, m)| m);
    let ui = &look.theme.ui;
    chip(s, look, fonts, (at.0 - grab, at.1 - size::TAB / 2.0), &title, |s, fonts, mid_x, mid_y| {
        let icon = Rect::new(mid_x - TAB_MARK / 2.0, mid_y - TAB_MARK / 2.0, TAB_MARK, TAB_MARK);
        match &mark {
            Some(m) => self::mark(s, fonts, look, m, icon),
            None => crate::ui::files::terminal_icon(s, icon.x, icon.y, TAB_MARK, ui.text),
        }
    });
}

/// A lifted tab at `at` (its top left): its icon, drawn by `icon` centred
/// on the point it's given, and `title`, on the selected fill with the
/// focus ring's border at 60%.
fn chip(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    at: (f32, f32),
    title: &Said,
    icon: impl FnOnce(&mut Scene, &mut Fonts, f32, f32),
) {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let title = fonts.fit_shown(Face::Ui, base, look.languages.show(title), 200.0);
    let width = 10.0 + TAB_MARK + 6.0 + fonts.measure(Face::Ui, base, title.text()) + 10.0;
    let rect = Rect::new(at.0, at.1, width, size::TAB);
    s.lifted = Some(rect);
    s.boxed(rect, ui.selected, over(ui.focus.with_alpha(0.6), ui.window), 1.0, 7.0);
    icon(s, fonts, rect.x + 10.0 + TAB_MARK / 2.0, rect.y + size::TAB / 2.0);
    s.items.push(Item::Text {
        x: rect.x + 10.0 + TAB_MARK + 6.0,
        baseline: baseline(fonts, Face::Ui, base, rect.y, size::TAB),
        face: Face::Ui,
        size: base,
        spacing: 0.0,
        colour: ui.text,
        text: title,
    });
}
