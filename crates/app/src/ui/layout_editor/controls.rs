//! A wrapping line keeps even the narrow section inside the settings pane.
use super::{Canvas, Press, Rect, Workspace, form, target};
use crate::language::{Message, Said, Shown};
use crate::model::theme::Rgba;
use crate::ui::canvas::Type;
use crate::ui::scene::over;
use crate::ui::text::Face;

const HEIGHT: f32 = 30.;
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

    fn next(&mut self, width: f32) -> Rect {
        let width = width.min(self.area.w);
        if self.x > self.area.x && self.x + width > self.area.right() {
            self.x = self.area.x;
            self.area.y += HEIGHT + GAP;
        }
        let r = Rect::new(self.x, self.area.y, width, HEIGHT);
        self.x = r.right() + GAP;
        r
    }

    pub(super) fn label(&mut self, c: &mut Canvas, label: impl Into<Said>) {
        let label = c.look.show(label);
        let style = style(c, c.ui().label);
        let width = c.measure(style, label.text()) + 4.;
        c.fitted_shown(self.next(width), style, label);
    }

    pub(super) fn button(&mut self, c: &mut Canvas, w: &Workspace, label: Message, action: Press) {
        let text = c.look.show(label);
        self.choice(c, w, Button::new(text, action));
    }

    pub(super) fn choice(&mut self, c: &mut Canvas, w: &Workspace, button: Button) -> Rect {
        let ui = c.ui();
        let label = style(c, if button.selected { ui.text_on_accent } else { ui.text });
        let width = button.width(c);
        let r = self.next(width);
        let target = target(w, button.action);
        let fill = if button.selected {
            ui.accent
        } else if c.look.hover.as_ref() == Some(&target) {
            ui.selected
        } else {
            over(ui.text.with_alpha(0.075), ui.pane)
        };
        c.s.rect(r, fill, 8.);
        c.fitted_shown(r.inset(0., PAD, 0., PAD), label, button.text);
        c.s.hit_area(r, target, button.tip);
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
    pub fn width(&self, c: &mut Canvas) -> f32 {
        c.measure(style(c, c.ui().text), self.text.text()).ceil() + 2. * PAD + 2.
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
