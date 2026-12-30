//! A wrapping line keeps even the narrow section inside the settings pane.
use super::{Canvas, Press, Rect, Workspace, form, target};
use crate::language::{Message, Said, Shown};
use crate::model::theme::Rgba;
use crate::ui::canvas::Type;
use crate::ui::scene::over;
use crate::ui::text::Face;

pub(super) const HEIGHT: f32 = 34.;
pub(super) const GAP: f32 = 6.;
const PAD: f32 = 10.;

pub(super) struct Line {
    area: Rect,
    x: f32,
}

impl Line {
    pub(super) fn new(area: Rect) -> Self {
        Self { area, x: area.x }
    }

    pub(super) fn bottom(&self) -> f32 {
        self.area.y + HEIGHT + 10.
    }

    pub(super) fn wrap(&mut self) {
        self.x = self.area.x;
        self.area.y += HEIGHT + GAP;
    }

    pub(super) fn next(&mut self, width: f32) -> Rect {
        let width = width.min(self.area.w);
        if self.x > self.area.x && self.x + width > self.area.right() {
            self.wrap();
        }
        let r = Rect::new(self.x, self.area.y, width, HEIGHT);
        self.x = r.right() + GAP;
        r
    }

    pub(super) fn button(&mut self, c: &mut Canvas, w: &Workspace, label: Message, action: Press) {
        let text = c.look.show(label);
        self.choice(c, w, Button::new(text, action));
    }

    pub(super) fn choice(&mut self, c: &mut Canvas, w: &Workspace, button: Button) -> Rect {
        let width = button.width(c);
        let r = self.next(width);
        button.draw(c, w, r);
        r
    }
}

pub(super) struct Button {
    pub text: Shown,
    pub tip: Shown,
    pub action: Press,
    pub selected: bool,
}

impl Button {
    pub fn draw(self, c: &mut Canvas, w: &Workspace, r: Rect) {
        let ui = c.ui();
        let label = style(c, if self.selected { ui.text_on_accent } else { ui.text });
        let leading = self.leading();
        let target = target(w, self.action.clone());
        let fill = if self.selected {
            ui.accent
        } else if c.look.hover.as_ref() == Some(&target) {
            ui.selected
        } else {
            over(ui.text.with_alpha(0.075), ui.pane)
        };
        c.s.rect(r, fill, 16.);
        if leading > 0. {
            self.mark(c, r.x + 19., r.y + r.h / 2.);
        }
        centered(c, r.inset(0., PAD, 0., PAD + leading), label, self.text);
        c.s.hit_area(r, target, self.tip);
    }

    fn leading(&self) -> f32 {
        match self.action {
            Press::Menu(super::Menu::Tree | super::Menu::Add(_)) | Press::Undo => 22.,
            _ => 0.,
        }
    }

    fn mark(&self, c: &mut Canvas, x: f32, y: f32) {
        let ink = c.ui().secondary;
        match self.action {
            Press::Menu(super::Menu::Tree) => {
                for (dx, dy) in [(-5., -5.), (4., -1.), (4., 5.)] {
                    c.s.boxed(Rect::new(x + dx - 2.5, y + dy - 2., 5., 4.), Default::default(), ink, 1.3, 1.);
                }
                c.s.line((x - 5., y - 3.), (x - 5., y + 5.), 1.3, ink);
                for dy in [-1., 5.] {
                    c.s.line((x - 5., y + dy), (x + 1., y + dy), 1.3, ink);
                }
            }
            Press::Undo => {
                let path = [(0., 5.), (4., 5.), (6., 3.), (6., 0.), (3., -2.), (-6., -2.)];
                for pair in path.windows(2) {
                    c.s.line((x + pair[0].0, y + pair[0].1), (x + pair[1].0, y + pair[1].1), 1.4, ink);
                }
                for dy in [-4., 4.] {
                    c.s.line((x - 6., y - 2.), (x - 2., y - 2. + dy), 1.4, ink);
                }
            }
            _ => crate::ui::sidebar::plus(c.s, x, y, 20., ink),
        }
    }

    pub fn primary(mut self) -> Self {
        self.selected = true;
        self
    }

    pub fn width(&self, c: &mut Canvas) -> f32 {
        c.measure(style(c, c.ui().text), self.text.text()).ceil() + 2. * PAD + 2. + self.leading()
    }

    pub fn new(text: Shown, action: Press) -> Self {
        Self { tip: text.clone(), text, action, selected: false }
    }
}

pub(super) fn style(c: &Canvas, colour: Rgba) -> Type {
    Type { face: Face::UiMedium, size: c.look.ui_size, colour }
}

pub(super) struct Switch {
    pub on: bool,
    pub action: Press,
}

pub(super) fn switch(c: &mut Canvas, w: &Workspace, row: Rect, label: impl Into<Said>, state: Switch) {
    let name = label.into();
    let at = form::Place { right: row.right(), y: row.y, key: "", name: name.clone(), under: false };
    c.fitted_shown(switch_label(row), style(c, c.ui().text), c.look.show(name));
    form::switch_to(c.s, c.look, at, state.on, target(w, state.action));
}

pub(super) fn switch_label(row: Rect) -> Rect {
    Rect { w: (row.w - form::switch_extent().w - GAP).max(0.), h: form::CONTROL, ..row }
}

pub(super) fn card(c: &mut Canvas, w: &Workspace, r: Rect) {
    let ui = c.ui();
    c.s.rect(Rect { y: r.y + 5., ..r }, Rgba::rgb(0, 0, 0).with_alpha(0.16), 18.);
    c.s.boxed(r, ui.dialog, ui.dialog_border, 1., 18.);
    c.s.unnamed_area(r, target(w, Press::Dismiss));
}

pub(super) fn centered(c: &mut Canvas, r: Rect, style: Type, text: Shown) {
    let width = c.measure(style, text.text());
    let dx = ((r.w - width) * 0.5).max(0.);
    c.fitted_shown(r.inset(0., 0., 0., dx), style, text);
}

pub(super) fn heading(c: &mut Canvas, r: Rect, title: impl Into<Said>) {
    let style = Type { face: Face::UiSemibold, size: c.look.ui_size * 1.3, colour: c.ui().text };
    c.fitted_shown(r, style, c.look.show(title));
}

pub(super) fn segment(c: &mut Canvas, w: &Workspace, r: Rect, buttons: Vec<Button>) {
    let ui = c.ui();
    c.s.rect(r, ui.field, 10.);
    let inner = r.inset(3., 3., 3., 3.);
    let width = inner.w / buttons.len() as f32;
    for (i, b) in buttons.into_iter().enumerate() {
        let at = Rect { x: inner.x + i as f32 * width, w: width, ..inner };
        let hit = target(w, b.action);
        if b.selected {
            c.s.rect(at, ui.dialog_border, 8.);
        } else if c.look.hover.as_ref() == Some(&hit) {
            c.s.rect(at, ui.selected, 8.);
        }
        let ink = if b.selected { ui.text } else { ui.secondary };
        centered(c, at.inset(0., 3., 0., 3.), style(c, ink), b.text);
        c.s.hit_area(at, hit, b.tip);
    }
}

pub(super) fn lock(c: &mut Canvas, r: Rect) {
    let ui = c.ui();
    c.s.rect(r, ui.selected, 14.);
    let (x, y) = (r.x + 17., r.y + r.h * 0.5);
    c.s.boxed(Rect::new(x - 4., y - 7., 8., 9.), Default::default(), ui.secondary, 1.5, 4.);
    c.s.rect(Rect::new(x - 6., y - 2., 12., 9.), ui.secondary, 2.);
    c.fitted_shown(r.inset(0., 6., 0., 31.), style(c, ui.secondary), c.look.show(super::words::locked()));
}
