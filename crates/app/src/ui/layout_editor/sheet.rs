//! A place to finish editing when the layout no longer draws the Settings tab.
use super::{Canvas, Line, Press, Rect, Target, Workspace, controls::Button, words};
use crate::model::workspace::Section;
use crate::ui::{App, form, input::KeyPress};
use yori_vt::KeyAction;

const WIDTH: f32 = 720.;
const MARGIN: f32 = 24.;
const PAD: f32 = 20.;
const HEADER: f32 = 48.;

pub(in crate::ui) fn draw(c: &mut Canvas, w: &Workspace) {
    if w.settings_section != Section::Layouts || !w.has_settings(w.layout.current()) {
        return;
    }
    let Some(form) = &c.look.form else { return };
    if c.s.app_settings.is_some_and(|page| page.view > 0.)
        && w.settings_tab.is_some_and(|pane| w.placement().in_view().contains(&pane))
    {
        return;
    }

    let (width, height) = c.s.size;
    let window = Rect::new(0., 0., width, height);
    let margin = MARGIN.min(width / 12.).min(height / 12.);
    let mut card = window.inset(margin, margin, margin, margin);
    card.w = card.w.min(WIDTH);
    card.x = ((width - card.w) / 2.).round();
    c.s.layout_sheet = true;
    c.s.hits.clear();
    c.s.dropdown_buttons.clear();
    c.s.cursor = None;
    c.s.rect(window, c.ui().window.with_alpha(0.48), 0.);
    c.s.boxed(card, c.ui().pane, c.ui().dialog_border, 1., 16.);
    c.s.unnamed_area(card, Target::SettingsPage);
    let inner = card.inset(PAD, PAD, PAD, PAD);
    header(c, w, form, inner);
    form::layout_rows(c, w, form, inner.inset(HEADER, 0., 0., 0.));
}

fn header(c: &mut Canvas, w: &Workspace, form: &form::Form, area: Rect) {
    let mut done = Button::new(c.look.show(words::done()), Press::Done);
    done.selected = true;
    let mut right = area.right();
    let look = c.look;
    let mut place = |button: Button| {
        let width = button.width(c).min((right - area.x).max(0.));
        let mut line = Line::new(Rect { x: right - width, w: width, ..area });
        right = line.choice(c, w, button).x - super::controls::GAP;
    };
    place(done);
    if w.previous_layout().is_some() && !w.editing_layout() {
        place(Button::new(look.show(words::undo()), Press::Undo));
    }
    let heading = Rect { w: (right - area.x).max(0.), h: 30., ..area };
    form::save_status(c.s, form, look, c.fonts, heading);
    let title = Rect { w: heading.w * 0.5, ..heading };
    let style = crate::ui::canvas::Type {
        face: crate::ui::text::Face::UiSemibold,
        size: c.look.ui_size * 1.35,
        colour: c.ui().text,
    };
    c.fitted_shown(title, style, c.look.show(w.settings_section.name()));
}

impl App {
    pub(in crate::ui) fn layout_sheet_key(&mut self, press: &KeyPress) -> bool {
        if !self.ui().scene.layout_sheet {
            return false;
        }
        if press.action == KeyAction::Press && press.chord_key() == Some("escape") {
            self.app_keys.insert(press.code);
            self.finish_layout_sheet();
        } else if press.action != KeyAction::Release {
            self.settings_key(press);
        }
        true
    }

    pub(super) fn finish_layout_sheet(&mut self) {
        if let Err(why) = self.workspace.close_settings_page() {
            self.workspace.say(why);
        }
        self.redraw();
    }
}
