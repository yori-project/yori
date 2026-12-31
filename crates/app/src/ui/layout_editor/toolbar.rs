//! The toolbar wraps at control boundaries and keeps the exit in view.
use super::controls::{self, Button, GAP, HEIGHT, style};
use super::{Canvas, Line, Menu, Node, Press, Rect, Said, Theirs, Workspace, add_side, form, picker, target, words};
use crate::model::layouts::{Changed, Says};
use crate::ui::{logo, scene::over};

const PAD: f32 = 16.;
const BANNER: f32 = 50.;

enum Tool {
    Brand(crate::language::Message),
    Picker,
    Lock,
    Button(Button),
    More,
}

impl Tool {
    fn width(&self, c: &mut Canvas) -> f32 {
        match self {
            Self::Brand(label) => 52. + c.measure(style(c, c.ui().text), c.look.show(label.clone()).text()) * 1.35,
            Self::Picker => 144.,
            Self::Lock => 172.,
            Self::Button(b) => (b.width(c) + 12.).max(84.),
            Self::More => HEIGHT,
        }
    }

    fn draw(self, c: &mut Canvas, w: &Workspace, r: Rect) {
        match self {
            Self::Brand(title) => {
                let mark = Rect::new(r.x, r.y + 1., 32., 32.);
                logo::letter_mark(c.s, c.look, c.fonts, mark, 21.);
                controls::heading(c, r.inset(0., 0., 0., 42.), title);
            }
            Self::Picker => picker(c, w, Rect { y: r.y + (r.h - form::CONTROL) / 2., h: form::CONTROL, ..r }),
            Self::Lock => controls::lock(c, r),
            Self::Button(b) => {
                b.draw(c, w, r);
            }
            Self::More => {
                let hit = target(w, Press::Menu(Menu::More));
                let hovered = c.look.hover.as_ref() == Some(&hit);
                c.s.rect(r, if hovered { c.ui().dialog_border } else { c.ui().selected }, 17.);
                for dx in [-6., 0., 6.] {
                    c.s.dot(r.x + r.w / 2. + dx, r.y + 17., 3., c.ui().secondary);
                }
                c.s.hit_area(r, hit, c.look.show(words::more()));
            }
        }
    }
}

fn tools(c: &Canvas, w: &Workspace, node: &Node) -> Vec<Tool> {
    let button = |label, press| Button::new(c.look.show(label), press);
    if !w.layouts.copies.editor.live {
        return vec![
            Tool::Brand(super::settings::section_layouts()),
            Tool::Picker,
            Tool::Button(super::landing::edit_button(c, w)),
            Tool::Button(button(words::done(), Press::Done)),
        ];
    }
    let mut tools =
        vec![Tool::Brand(words::title()), Tool::Picker, Tool::Button(button(words::tree(), Press::Menu(Menu::Tree)))];
    if w.editable_layout() {
        let add = button(words::add_block(), Press::Menu(Menu::Add(add_side(w, node))));
        tools.push(Tool::Button(add));
        if w.previous_layout().is_some() && !w.editing_layout() {
            tools.push(Tool::Button(button(words::undo(), Press::Undo)));
        }
    } else {
        tools.push(Tool::Lock);
        tools.push(Tool::Button(super::landing::edit_button(c, w)));
    }
    tools.push(Tool::More);
    let exit = if w.layout_has_panes() { words::back() } else { words::done() };
    tools.push(Tool::Button(button(exit, Press::Done).primary()));
    tools
}

pub(super) struct Toolbar {
    pub bar: Rect,
    buttons: Vec<(Tool, Rect)>,
    changes: Vec<Changed>,
}

pub(super) fn arrange(c: &mut Canvas, w: &Workspace, window: Rect, node: &Node) -> Toolbar {
    let tools = tools(c, w, node);
    let widths: Vec<_> = tools.iter().map(|t| t.width(c)).collect();
    let full = widths.iter().sum::<f32>() + GAP * (widths.len() - 1) as f32 + PAD * 2.;
    let margin = (window.w * 0.035).min(50.);
    let width = full.min(window.w - 2. * margin);
    let top = if super::overlay::narrow(window.w) { 16. } else { (window.h * 0.075).min(60.) };
    let mut bar = Rect::new(window.w - width - margin, top, width, 0.);
    let mut line = Line::new(bar.inset(PAD, PAD, 0., PAD));
    let split = full > width && full - widths[0] - widths[1] - GAP * 2. <= width;
    let mut buttons = Vec::new();
    for (tool, width) in tools.into_iter().zip(widths) {
        if split && buttons.len() == 2 {
            line.wrap();
        }
        buttons.push((tool, line.next(width)));
    }
    bar.h = line.bottom() - top + PAD - 10.;
    let changes = if w.layouts.copies.editor.live && w.editable_layout() { w.window_changes() } else { Vec::new() };
    if !changes.is_empty() {
        bar.h += BANNER + 8.;
    }
    Toolbar { bar, buttons, changes }
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, toolbar: Toolbar) {
    let Toolbar { bar, buttons, changes } = toolbar;
    controls::card(c, w, bar);
    for (tool, at) in buttons {
        tool.draw(c, w, at);
    }
    if !changes.is_empty() {
        banner(c, w, Rect::new(bar.x + PAD, bar.bottom() - PAD - BANNER, bar.w - 2. * PAD, BANNER), &changes);
    }
}

pub(super) fn banner(c: &mut Canvas, w: &Workspace, at: Rect, changes: &[Changed]) {
    let ui = c.ui();
    let tint = over(ui.warning.with_alpha(0.12), ui.dialog);
    c.s.boxed(at, tint, ui.warning.with_alpha(0.45), 1., 12.);
    let save = Button::new(c.look.show(words::save()), Press::Save).primary();
    let width = save.width(c).min(at.w * 0.52);
    let button = Rect::new(at.right() - width - 8., at.y + 8., width, HEIGHT);
    Line::new(button).choice(c, w, save);
    let left = at.inset(2., width + 12., 2., 12.);
    let label = c.look.show(words::changed());
    c.fitted_shown(Rect { h: 23., ..left }, style(c, ui.text), label.clone());
    let detail = c.look.show(description(w, &changes[0]));
    c.fitted_shown(Rect { y: left.y + 22., h: 22., ..left }, style(c, ui.secondary), detail);
    if c.s.layout_overlay.is_some() {
        c.s.hit_area(left, target(w, Press::Menu(Menu::Changes)), label);
    }
}

pub(super) fn description(w: &Workspace, change: &Changed) -> Said {
    let detail: Said = match &change.says {
        Says::Size(px) => words::pixels(Theirs::number(px.round())).into(),
        Says::Folded(true) => words::folded().into(),
        Says::Folded(false) => words::unfolded().into(),
        Says::Hidden(true) => words::hidden().into(),
        Says::Hidden(false) => words::visible().into(),
        Says::First(child) => words::shows_child(Theirs::name(child)).into(),
    };
    let change_name = words::state(Theirs::name(change.node.as_str()), detail);
    if w.layouts.copies.editor.unsupported.contains(change) {
        return words::heading(words::kept(), change_name).into();
    }
    change_name.into()
}
