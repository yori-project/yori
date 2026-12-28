//! The setup screen: what Yori may set up, on which of your machines, and one
//! button. A card over the window, terminals running behind it.

mod rows;

use super::App;
use super::canvas::{Canvas, Type};
use super::input::KeyPress;
use super::scene::{Look, Scene, Target, over};
use super::text::{Face, Fonts};
use crate::language::messages::setup;
use crate::language::{Message, Said, Theirs};
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::setup::{Hit, Opened, SetupScreen, StepId};
use crate::model::workspace::Workspace;
use crate::model::workspace::machine_settings::setup::{Phase, RowState, step_said};
use std::time::Instant;
use yori_vt::KeyAction;

const WIDTH: f32 = 520.0;
const PAD: f32 = 28.0;
const RADIUS: f32 = 18.0;
/// The gap between the card's parts.
const GAP: f32 = 22.0;
const TITLE: f32 = 28.0;
/// A step's icon.
const ICON: f32 = 40.0;
const BUTTON: f32 = 40.0;
/// The room kept between the card and the window's edges.
const MARGIN: f32 = 16.0;

/// Draw the screen over everything, a scrim behind it.
pub(super) fn draw(s: &mut Scene, w: &Workspace, screen: &SetupScreen, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let (sw, sh) = s.size;
    s.rect(Rect::new(0.0, 0.0, sw, sh), ui.window.with_alpha(0.55), 0.0);
    s.unnamed_area(Rect::new(0.0, 0.0, sw, sh), Target::Setup(Hit::Outside));
    let width = (sw - 2.0 * MARGIN).clamp(280.0, WIDTH);
    let x = ((sw - width) / 2.0).round();

    // Drawn aside first, to know how tall it is.
    let mut body = Scene { size: s.size, ..Scene::default() };
    let mut c = Canvas { s: &mut body, look, fonts };
    let inner = Rect::new(x + PAD, PAD, width - 2.0 * PAD, sh - 2.0 * (MARGIN + PAD));
    let height = draw_body(&mut c, w, screen, inner) + PAD;
    let top = ((sh - height) / 2.0).max(MARGIN).round();
    super::share::shift::shift(&mut body, top);

    let card = Rect::new(x, top, width, height);
    s.boxed(card, ui.dialog, ui.dialog_border, 1.0, RADIUS);
    s.unnamed_area(card, Target::Setup(Hit::Card));
    s.setup_last_line = body.setup_last_line;
    s.items.append(&mut body.items);
    s.hits.append(&mut body.hits);
}

/// The card's parts from `at`'s top, in at most its height. Where they end.
fn draw_body(c: &mut Canvas, w: &Workspace, screen: &SetupScreen, at: Rect) -> f32 {
    let ui = c.ui();
    let is_news = !screen.first && screen.opened != Opened::ByPerson;
    let title = if is_news { setup::new_title() } else { setup::title() };
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 22.0 / 13.0, colour: ui.text };
    let title = c.look.show(title);
    c.text(Rect::new(at.x, at.y, at.w, TITLE), set, title);
    let mut y = at.y + TITLE + GAP;
    for (title, line) in steps_said(w, screen) {
        y = draw_step(c, Rect::new(at.x, y, at.w, ICON), (title, line)) + GAP;
    }
    let room = (at.bottom() - y - GAP - BUTTON).max(rows::ROW);
    let list = Rect::new(at.x, y, at.w, room);
    y = match &screen.changes {
        Some(changes) => rows::draw_changes(c, w, changes, list),
        None => rows::draw_machines(c, &w.setup_rows(), screen.from, screen.focused_row, list),
    };
    draw_buttons(c, w, screen, Rect::new(at.x, y + GAP, at.w, BUTTON));
    y + GAP + BUTTON
}

/// Each step's words, as the first machine that has it tells them.
fn steps_said(w: &Workspace, screen: &SetupScreen) -> Vec<(Said, Said)> {
    let book = &w.machine_settings.setup;
    let of = |id: &StepId| {
        let mut told = screen.rows.iter().flat_map(|row| book.steps(&row.machine));
        told.find(|step| &StepId::of(step) == id).map(step_said)
    };
    screen.steps.iter().filter_map(of).collect()
}

/// A step: Yori's prompt on the accent, its title, and what it gives. Where it
/// ends.
fn draw_step(c: &mut Canvas, at: Rect, (title, line): (Said, Said)) -> f32 {
    let ui = c.ui();
    c.s.rect(Rect::new(at.x, at.y, ICON, ICON), ui.accent, 12.0);
    let (x, y, ink) = (at.x, at.y, ui.text_on_accent);
    c.s.line((x + 12.0, y + 14.5), (x + 17.5, y + 20.0), 2.4, ink);
    c.s.line((x + 17.5, y + 20.0), (x + 12.0, y + 25.5), 2.4, ink);
    c.s.line((x + 20.5, y + 26.0), (x + 28.0, y + 26.0), 2.4, ink);

    let text = Rect::new(at.x + ICON + 14.0, at.y, at.w - ICON - 14.0, 20.0);
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 15.0 / 13.0, colour: ui.text };
    let title = c.look.show(title);
    c.fitted_shown(text, set, title);
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour: ui.muted };
    let line_h = (c.look.ui_size * 20.0 / 13.0).round();
    let mut y = text.bottom() + 4.0;
    let line = c.look.show(line);
    for line in c.wrap(set, &line, text.w) {
        c.text(Rect::new(text.x, y, text.w, line_h), set, line);
        y += line_h;
    }
    y.max(at.y + ICON)
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Accent,
    Plain,
    /// The accent's, dimmed: there is nothing to press it for.
    Waiting,
}

struct ButtonAt {
    right: f32,
    y: f32,
}

fn draw_buttons(c: &mut Canvas, w: &Workspace, screen: &SetupScreen, row: Rect) {
    let right = row.right();
    match w.setup_phase() {
        Phase::Choosing => {
            let ticked = w.setup_rows().iter().any(|row| row.state == RowState::Choose { ticked: true });
            let style = if ticked { Style::Accent } else { Style::Waiting };
            let left = button(c, ButtonAt { right, y: row.y }, setup::set_up(), Hit::SetUp, style);
            button(c, ButtonAt { right: left - 10.0, y: row.y }, setup::not_now(), Hit::NotNow, Style::Plain);
            if ticked || screen.changes.is_some() {
                let words = if screen.changes.is_some() { setup::back_to_machines() } else { setup::see_changes() };
                draw_link(c, row, words);
            }
        }
        Phase::Working => {
            button(c, ButtonAt { right, y: row.y }, setup::continue_in_background(), Hit::Finish, Style::Plain);
        }
        Phase::Finished => {
            button(c, ButtonAt { right, y: row.y }, setup::done(), Hit::Finish, Style::Accent);
        }
    }
}

/// A button whose right edge is at `at.right`: its left edge.
fn button(c: &mut Canvas, at: ButtonAt, words: Message, hit: Hit, style: Style) -> f32 {
    let ui = c.ui();
    let label = c.look.show(words);
    let target = Target::Setup(hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let colour = if style == Style::Plain { ui.text } else { ui.text_on_accent };
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 14.0 / 13.0, colour };
    let text_w = c.measure(set, label.text());
    let width = (text_w + if style == Style::Plain { 36.0 } else { 48.0 }).ceil();
    let r = Rect::new(at.right - width, at.y, width, BUTTON);
    match style {
        Style::Accent if hovered => c.s.rect(r, over(ui.text.with_alpha(0.12), ui.accent), 12.0),
        Style::Accent => c.s.rect(r, ui.accent, 12.0),
        Style::Waiting => c.s.rect(r, ui.accent.with_alpha(0.4), 12.0),
        Style::Plain => {
            c.s.boxed(r, if hovered { ui.selected } else { ui.dialog }, ui.button_border, 1.0, 12.0);
        }
    }
    c.text(Rect::new(r.x + ((r.w - text_w) / 2.0).round(), r.y, text_w, r.h), set, label.clone());
    if style != Style::Waiting {
        c.s.hit_area(r, target, label);
    }
    r.x
}

fn draw_link(c: &mut Canvas, row: Rect, words: Message) {
    let ui = c.ui();
    let target = Target::Setup(Hit::Changes);
    let colour = if c.look.hover.as_ref() == Some(&target) { ui.text } else { ui.muted };
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour };
    let label = c.look.show(words);
    let width = c.measure(set, label.text());
    c.text(Rect::new(row.x, row.y, width, row.h), set, label.clone());
    c.s.rect(Rect::new(row.x, row.y + row.h / 2.0 + c.look.ui_size * 0.7, width, 1.0), colour, 0.0);
    c.s.hit_area(Rect::new(row.x, row.y, width, row.h), target, label);
}

/// "Set up" on the row of a machine that needs it, left of the row's `button`:
/// where the row's buttons now start.
pub(super) fn draw_mark(c: &mut Canvas, w: &Workspace, m: &MachineView, button: Rect) -> Rect {
    if !w.is_marked_for_setup(&m.id) {
        return button;
    }
    let ui = c.ui();
    let hit = Target::Setup(Hit::Mark(m.id.clone()));
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.0 / 13.0, colour: ui.text };
    let label = c.look.show(setup::set_up());
    let text_w = c.measure(set, label.text());
    let b = Rect::new(button.x - 6.0 - text_w - 12.0, button.y + (button.h - 22.0) / 2.0, text_w + 12.0, 22.0);
    let fill = if c.look.hover.as_ref() == Some(&hit) { ui.selected } else { ui.accent.with_alpha(0.3) };
    c.s.rect(b, fill, 5.0);
    c.text(Rect::new(b.x + 6.0, b.y, text_w, b.h), set, label);
    let name = Theirs::name(&m.name);
    c.s.hit_area(b, hit, c.look.show(setup::needs_setup_on(name)));
    b
}

impl App {
    /// A click while the screen is open.
    pub(super) fn setup_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        if button != yori_vt::MouseButton::Left {
            return;
        }
        match target {
            Target::Setup(hit) => self.setup_click(hit.clone()),
            _ => self.setup_click(Hit::Outside),
        }
    }

    pub(super) fn setup_click(&mut self, hit: Hit) {
        self.redraw();
        if self.handle_direct_setup_hit(&hit) {
            return;
        }
        // One meant for what was under a screen that has just opened.
        if self.workspace.win().setup.as_ref().is_none_or(|screen| !screen.answerable(Instant::now())) {
            return;
        }
        match hit {
            Hit::Outside | Hit::Finish => self.workspace.close_setup(),
            Hit::Tick(machine) => self.workspace.tick_setup(&machine),
            Hit::SetUp => self.workspace.begin_setup(),
            Hit::NotNow => self.workspace.decline_setup(),
            Hit::Changes => self.workspace.turn_setup_changes(),
            Hit::Retry(machine) => self.workspace.retry_setup(&machine),
            Hit::Card | Hit::Problem(_) | Hit::Mark(_) | Hit::StepAction { .. } | Hit::UndoAdded => {}
        }
    }

    fn handle_direct_setup_hit(&mut self, hit: &Hit) -> bool {
        match hit {
            Hit::Mark(machine) => self.workspace.open_setup_of(machine),
            Hit::StepAction { machine, step, action } => self.workspace.setup_step_action(machine, step, *action),
            Hit::UndoAdded => self.workspace.undo_added_setup(),
            _ => return false,
        }
        true
    }

    /// Keys while the screen is open. One that opened by itself takes only
    /// Escape: a person typing never agrees to anything.
    pub(super) fn setup_key(&mut self, press: &KeyPress) {
        if press.action != KeyAction::Press {
            return;
        }
        let Some(key) = press.chord_key() else { return };
        if key == "escape" {
            self.workspace.close_setup();
            self.redraw();
            return;
        }
        let by_person = self.workspace.win().setup.as_ref().is_some_and(|screen| screen.opened == Opened::ByPerson);
        if by_person && self.setup_person_key(key) {
            self.redraw();
        }
    }

    fn setup_person_key(&mut self, key: &str) -> bool {
        match key {
            "enter" => self.setup_enter(),
            "tab" | "down" => self.workspace.move_setup_focus(1),
            "shift+tab" | "up" => self.workspace.move_setup_focus(-1),
            "space" => self.workspace.toggle_focused_setup(),
            _ => return false,
        }
        true
    }

    fn setup_enter(&mut self) {
        match self.workspace.setup_phase() {
            Phase::Choosing => self.workspace.begin_setup(),
            Phase::Working | Phase::Finished => self.workspace.close_setup(),
        }
    }
}

#[cfg(test)]
mod tests;
