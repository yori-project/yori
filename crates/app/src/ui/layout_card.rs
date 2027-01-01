//! The card at the window's foot that says what its layout has no place for,
//! or what is wrong with a layout's file. It is over everything but a dialog,
//! and takes neither the keyboard nor the focus.

#[cfg(test)]
mod tests;

use super::App;
use super::canvas::{Canvas, Type};
use super::event_loop::config_file_shown;
use super::input::KeyPress;
use super::scene::{Look, Scene, Target};
use super::share::button::{Style, Words, button};
use super::text::{Face, Fonts};
use crate::language::Said;
use crate::language::messages::layouts as says;
use crate::model::layout::Rect;
use crate::model::layout_card::{LayoutCard, Surroundings};
use crate::model::theme::Rgba;
use yori_vt::KeyAction;

/// Its widest.
const WIDTH: f32 = 460.0;
/// From its edge to its content.
const PAD: f32 = 16.0;
/// How far it keeps from the window's edges.
const FROM_EDGE: f32 = 16.0;
/// Between its parts.
const BETWEEN: f32 = 8.0;
/// Between two of its buttons.
const BETWEEN_BUTTONS: f32 = 8.0;
/// How much taller than its text a line is.
const LINE: f32 = 6.0;

/// Something on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The card itself.
    Card,
    /// Copy what an agent needs to mend the layout.
    CopyForAgent,
    /// Show Yori's own layout.
    Reset,
    /// Open the page asked for in the system's browser.
    OpenOutside,
    /// Close the card.
    Close,
}

/// A quiet line has no trace or layout actions. It takes no focus.
pub(super) fn notice(s: &mut Scene, line: &Said, look: &Look, fonts: &mut Fonts) {
    let width = (s.size.0 - 2.0 * FROM_EDGE).clamp(0.0, WIDTH);
    let available = (width - 3.0 * PAD).max(0.0);
    let lines = fonts.wrap(Face::Ui, look.ui_size, &look.show(line.clone()), available);
    let step = look.ui_size + LINE;
    let height = look.ui_size + 2.0 * PAD + lines.len().saturating_sub(1) as f32 * step;
    let area = Rect::new((s.size.0 - width) / 2.0, s.size.1 - height - FROM_EDGE, width, height);
    let ui = &look.theme.ui;
    s.boxed(area, ui.dialog, ui.dialog_border, 1.0, 12.0);
    s.hit_area(area, Target::LayoutCard(Hit::Close), look.show(says::close()));
    let mut c = Canvas { s, look, fonts };
    let text = Type { face: Face::Ui, size: look.ui_size, colour: ui.text };
    let room = Rect::new(area.x + PAD, area.y, available, look.ui_size + 2.0 * PAD);
    for (index, words) in lines.into_iter().enumerate() {
        c.fitted_shown(Rect { y: room.y + index as f32 * step, ..room }, text, words);
    }
    c.text(Rect { x: room.right(), w: PAD, ..room }, text, crate::language::Theirs::code("×"));
}

/// Draw `card` over the window's foot.
pub(super) fn draw(s: &mut Scene, card: &LayoutCard, look: &Look, fonts: &mut Fonts) {
    let width = (s.size.0 - 2.0 * FROM_EDGE).clamp(0.0, WIDTH);
    let mut body = Scene { size: s.size, ..Scene::default() };
    let x = ((s.size.0 - width) / 2.0).round();
    let room = Rect::new(x + PAD, PAD, width - 2.0 * PAD, 0.0);
    let below = words(&mut body, card, look, fonts, room);
    let foot = buttons(&mut body, card, look, fonts, below);
    let at = Rect::new(x, (s.size.1 - FROM_EDGE - foot - PAD).max(0.0).round(), width, foot + PAD);
    super::share::shift::shift(&mut body, at.y);
    let ui = &look.theme.ui;
    s.boxed(at, ui.dialog, ui.dialog_border, 1.0, 12.0);
    s.unnamed_area(at, Target::LayoutCard(Hit::Card));
    s.items.append(&mut body.items);
    s.hits.append(&mut body.hits);
}

/// What `card` says, from the top of `room` down: where the buttons go.
fn words(s: &mut Scene, card: &LayoutCard, look: &Look, fonts: &mut Fonts, room: Rect) -> Rect {
    let ui = &look.theme.ui;
    let mut c = Canvas { s, look, fonts };
    let mut y = room.y;
    let mut say = |words: Said, face: Face, colour: Rgba, smaller: f32| {
        let set = Type { face, size: look.ui_size - smaller, colour };
        for line in c.wrap(set, &look.show(words), room.w) {
            let row = Rect::new(room.x, y, room.w, set.size + LINE);
            c.fitted_shown(row, set, line);
            y += row.h;
        }
        y += BETWEEN;
    };
    say(card.title(), Face::UiSemibold, ui.text, 0.0);
    say(card.sentence(), Face::Ui, ui.secondary, 0.0);
    if let Some(place) = card.place() {
        say(place, Face::Ui, ui.label, 1.0);
    }
    Rect { y, ..room }
}

/// The card's buttons, from the right, in rows where one is too short for
/// all: where the last ends.
fn buttons(s: &mut Scene, card: &LayoutCard, look: &Look, fonts: &mut Fonts, room: Rect) -> f32 {
    let mut all = vec![
        (Words::one(says::close()), Hit::Close, Style::Plain),
        (Words::one(says::reset()), Hit::Reset, Style::Plain),
        (Words::one(says::copy_for_agent()), Hit::CopyForAgent, Style::Accent),
    ];
    if card.page().is_some() {
        all.push((Words::one(says::open_outside()), Hit::OpenOutside, Style::Plain));
    }
    let (mut right, mut y, mut foot) = (room.right(), room.y, room.y);
    for (words, hit, style) in all {
        let mut one = Scene { size: s.size, ..Scene::default() };
        let mut at = button(&mut one, look, fonts, (right, y), &words, Target::LayoutCard(hit), style);
        if at.x < room.x && right < room.right() {
            (right, y) = (room.right(), at.bottom() + BETWEEN_BUTTONS);
            one = Scene { size: s.size, ..Scene::default() };
            at = button(&mut one, look, fonts, (right, y), &words, Target::LayoutCard(hit), style);
        }
        s.items.append(&mut one.items);
        s.hits.append(&mut one.hits);
        (right, foot) = (at.x - BETWEEN_BUTTONS, at.bottom());
    }
    foot
}

impl App {
    /// A click on the card.
    pub(super) fn layout_card_click(&mut self, hit: Hit) {
        self.redraw();
        match hit {
            Hit::Card => {}
            Hit::Close => {
                self.dismiss_layout_message();
            }
            Hit::Reset => self.workspace.reset_layout(),
            Hit::OpenOutside => {
                let card = self.workspace.win_mut().layout_card.take();
                if let Some(page) = card.as_ref().and_then(LayoutCard::page) {
                    self.links.open(page);
                }
            }
            Hit::CopyForAgent => {
                let around = Surroundings {
                    version: &yori_version::Version::parse(yori_version::stamped!()).shown(),
                    system: std::env::consts::OS,
                    layouts: &config_file_shown(&self.paths, "layouts"),
                };
                self.workspace.copy_out = self.workspace.win().layout_card.as_ref().map(|c| c.for_agent(&around));
                self.flush_copy_out();
            }
        }
    }

    pub(super) fn dismiss_layout_message(&mut self) -> bool {
        let view = self.workspace.win_mut();
        view.layout_card.take().is_some() || view.layout_notice.take().is_some()
    }

    /// Escape closes the card, once nothing that has the keyboard took it.
    pub(super) fn layout_card_took_key(&mut self, press: &KeyPress) -> bool {
        let closes = press.action == KeyAction::Press && press.chord_key() == Some("escape");
        if !closes || !self.dismiss_layout_message() {
            return false;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        true
    }
}
