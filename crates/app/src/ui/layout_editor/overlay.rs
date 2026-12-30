//! One layer over the solved window, including the no-Panes continuation.
use super::words;
use super::{Canvas, Press, Rect, Workspace, canvas, controls, inspector, menus, selected, surface, target, toolbar};
use crate::ui::scene::Scene;

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::ui) struct Overlay {
    pub dock: Rect,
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
    c.s.hits.clear();
    c.s.dropdown_buttons.clear();
    c.s.cursor = None;
    c.s.unnamed_area(window, target(w, Press::Dismiss));
    let desk = c.look.theme.chrome.as_ref().map_or(c.ui().window, |t| t.desk);
    c.s.rect(window, desk.with_alpha(0.39), 0.);
    let node = selected(w);
    let toolbar = toolbar::arrange(c, w, window, node);
    let free = window.inset(toolbar.bar.bottom() + 12., 14., 14., 14.);
    let dock = dock(w, free, window.w);
    let between = Rect::new(0., free.y, width, (dock.y - free.y).max(0.));
    c.s.layout_overlay = Some(Overlay { dock, between, ..Overlay::default() });
    surface::draw(c, w, window, node);
    toolbar::draw(c, w, toolbar);
    let body = inspector::draw(c, w, dock, node);
    let menu = menus::draw(c, w, window, node);
    c.s.layout_overlay = Some(Overlay { dock, between, body, menu });
}

pub(super) fn narrow(width: f32) -> bool {
    width < 808.
}

fn dock(w: &Workspace, free: Rect, window_width: f32) -> Rect {
    let narrow = narrow(window_width);
    let width = if narrow { free.w.min(490.) } else { 364. };
    let height = if narrow { (free.h * 0.64).clamp(300., 410.) } else { 556. };
    let (width, height) = (width.min(free.w), height.min(free.h));
    let max_x = free.right() - width;
    let max_y = free.bottom() - height;
    let default = if narrow { (free.x + (free.w - width) / 2., max_y) } else { (max_x - 28., max_y - 35.) };
    let editor = &w.layouts.copies.editor;
    if narrow && (editor.aiming || editor.resize.is_some()) {
        return Rect::new(default.0, free.bottom() - 60., width, 60.);
    }
    let (x, y) = editor.moving_dock.or(editor.dock).unwrap_or(default);

    Rect::new(x.max(free.x).min(max_x), y.max(free.y).min(max_y), width, height)
}
