//! One layer over the solved window, including the no-Panes continuation.
use super::{Canvas, Press, Rect, Workspace};
use crate::ui::scene::Scene;

use super::{canvas, controls, inspector, menus, selected, surface, target, toolbar, words};

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::ui) struct Overlay {
    pub bar: Rect,
    pub dock: Rect,
    pub free: Rect,
    pub between: Rect,
    pub body: Scroll,
    pub menu: Option<Scroll>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::ui) struct Scroll {
    pub view: Rect,
    pub offset: f32,
    pub most: f32,
}

impl Scroll {
    pub fn draw(c: &mut Canvas, view: Rect, wanted: f32, draw: impl Fn(&mut Canvas, Rect) -> f32) -> Self {
        let mut measure = Scene::default();
        let mut ruler = Canvas { s: &mut measure, look: c.look, fonts: c.fonts };
        let height = draw(&mut ruler, view) - view.y;
        let most = (height - view.h).max(0.);
        let offset = wanted.clamp(0., most);
        canvas::clipped(c, view, |c| draw(c, Rect { y: view.y - offset, ..view }));
        if most > 0. {
            let h = (view.h * view.h / height).max(14.).min(view.h);
            let y = view.y + (view.h - h) * offset / most;
            c.s.rect(Rect::new(view.right() + 3., y, 3., h), c.ui().label.with_alpha(0.6), 2.);
        }
        Self { view, offset, most }
    }
}

pub(in crate::ui) fn placeholder(c: &mut Canvas, rect: Rect) {
    controls::centered(c, rect, controls::style(c, c.ui().label), c.look.show(words::panes()));
}

pub(in crate::ui) fn draw(c: &mut Canvas, w: &Workspace) {
    if !w.layout_overlay() {
        return;
    }
    paint(c, w);
}

pub(super) fn paint(c: &mut Canvas, w: &Workspace) {
    let (width, height) = c.s.size;
    let window = Rect::new(0., 0., width, height);
    let node = selected(w);
    let toolbar = toolbar::arrange(c, w, window, node);
    if !w.layouts.copies.editor.live {
        c.s.layout_overlay = Some(Overlay { bar: toolbar.bar, ..Overlay::default() });
        toolbar::draw(c, w, toolbar);
        return;
    }
    c.s.hits.clear();
    c.s.dropdown_buttons.clear();
    c.s.cursor = None;
    c.s.unnamed_area(window, target(w, Press::Dismiss));
    let desk = c.look.theme.chrome.as_ref().map_or(c.ui().window, |t| t.desk);
    c.s.rect(window, desk.with_alpha(0.39), 0.);
    let free = window.inset(toolbar.bar.bottom() + 12., 14., 14., 14.);
    let dock = dock(c, w, free, node);
    let between = Rect::new(0., free.y, width, (dock.y - free.y).max(0.));
    let overlay = Overlay { bar: toolbar.bar, dock, free, between, ..Overlay::default() };
    c.s.layout_overlay = Some(overlay);
    surface::draw(c, w, window, node);
    toolbar::draw(c, w, toolbar);
    let body = inspector::draw(c, w, dock, node);
    surface::resize_preview(c, w, node, window);
    let menu = menus::draw(c, w, window, node);
    c.s.layout_overlay = Some(Overlay { body, menu, ..overlay });
}

pub(super) fn narrow(width: f32) -> bool {
    width < 808.
}

fn dock(c: &Canvas, w: &Workspace, free: Rect, node: &super::Node) -> Rect {
    let narrow = narrow(c.s.size.0);
    let width = if narrow { free.w.min(490.) } else { 364. };
    let height = if narrow { (free.h * 0.64).clamp(300., 410.) } else { 556. };
    let (width, height) = (width.min(free.w), height.min(free.h));
    let middle = free.x + (free.w - width) / 2.;
    let editor = &w.layouts.copies.editor;
    if narrow && (editor.aiming || editor.resize.is_some()) {
        let height = free.h.min(60.);
        return Rect::new(middle, free.bottom() - height, width, height);
    }
    let candidate = |(x, y)| within(Rect::new(x, y, width, height), free);
    if let Some(point) = editor.moving_dock.or(editor.dock) {
        return candidate(point);
    }
    let bottom = free.bottom() - height;
    if narrow {
        return candidate((middle, bottom));
    }
    let right = candidate((free.right() - width - 28., bottom - 35.));
    let left = candidate((free.x + 28., bottom - 35.));
    if surface::overlap(c, w, node, left) < surface::overlap(c, w, node, right) {
        return left;
    }
    right
}

pub(super) fn within(r: Rect, bounds: Rect) -> Rect {
    let w = r.w.min(bounds.w);
    let h = r.h.min(bounds.h);
    let x = r.x.min(bounds.right() - w).max(bounds.x);
    let y = r.y.min(bounds.bottom() - h).max(bounds.y);
    Rect::new(x, y, w, h)
}
