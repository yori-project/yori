//! The layout picker and copy actions in the Settings pane.
use super::controls::{self, Button};
use super::{Canvas, Command, Line, Press, Rect, Workspace, form, picker, preview, selected, words};

pub(in crate::ui) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let width = column.w.min(620.);
    let area = Rect { w: width, ..column };
    let inner = area.inset(16., 16., 0., 16.);
    let top = Rect { h: form::CONTROL, ..inner };
    let (field, badge) = picker_layout(w, top);
    let stacked = badge.is_some_and(|r| r.y > top.y);
    let height = (inner.w * 0.55).clamp(90., 240.);
    let picture = Rect { y: top.bottom() + if stacked { 56. } else { 16. }, h: height, ..inner };
    let actions = Rect { y: picture.bottom() + 16., ..inner };
    let changes = w.window_changes();
    let banner = !changes.is_empty() && badge.is_none();
    let mut line = Line::new(Rect { y: actions.y + if banner { 60. } else { 0. }, ..actions });
    let buttons: Vec<_> = actions_for(c, w).into_iter().map(|b| (line.next(b.width(c)), b)).collect();
    let bottom = line.bottom() + 6.;
    c.s.boxed(Rect { h: bottom - area.y, ..area }, c.ui().dialog, c.ui().dialog_border, 1., 18.);
    picker(c, w, field);
    if let Some(at) = badge {
        controls::lock(c, at);
    }
    c.s.rect(picture, c.ui().field, 12.);
    preview::draw(c, w, picture.inset(10., 10., 10., 10.), selected(w));
    if banner {
        super::toolbar::banner(c, w, Rect { h: 50., ..actions }, &changes);
    }
    for (at, button) in buttons {
        button.draw(c, w, at);
    }
    bottom + 12.
}

fn picker_layout(w: &Workspace, top: Rect) -> (Rect, Option<Rect>) {
    let field = |room: f32| Rect { w: room.min(320.), ..top };
    if w.editable_layout() {
        return (field(top.w), None);
    }
    let badge = Rect::new(top.right() - 170., top.y, 170., 30.);
    if top.w < 346. {
        let below = Rect { x: top.x, y: top.bottom() + 8., w: top.w.min(badge.w), ..badge };
        return (field(top.w), Some(below));
    }
    (field(top.w - 182.), Some(badge))
}

pub(super) fn edit_button(c: &Canvas, w: &Workspace) -> Button {
    let (word, action) =
        if w.editable_layout() { (words::edit(), Press::Start) } else { (words::fork(), Press::DuplicateToEdit) };
    Button::new(c.look.show(word), action).primary()
}

fn actions_for(c: &Canvas, w: &Workspace) -> Vec<Button> {
    let button = |word, press| Button::new(c.look.show(word), press);
    let mut actions = vec![edit_button(c, w)];
    if w.editable_layout() {
        actions.push(button(words::duplicate(), Press::Command(Command::DuplicateLayout)));
    }
    actions.push(button(words::save_as(), Press::Command(Command::SaveLayoutAs)));
    actions.push(button(words::reset(), Press::Command(Command::ResetLayout)));
    actions
}
