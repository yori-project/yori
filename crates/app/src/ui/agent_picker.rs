//! The first-click preferred agent picker dialog: opened when clicking a
//! pin's quick agent button while no favourite agent is set yet and multiple
//! catalog agents are installed on that machine.

use super::App;
use super::canvas::{Canvas, Type};
use super::input::KeyPress;
use super::menu_look::{self, Lit};
use super::scene::{Look, Scene, Target, mark, over};
use super::text::{Face, Fonts};
use crate::language::Theirs;
use crate::language::messages::{sidebar, words};
use crate::model::agent_picker::{AgentPicker, Hit};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use yori_vt::KeyAction;

const WIDTH: f32 = 420.0;
const PAD: f32 = 20.0;
const ROW_H: f32 = 36.0;
const FOOTER_H: f32 = 48.0;
const MAX_ROWS: usize = 8;

/// Draw the modal preferred agent picker over a scrim.
pub(super) fn draw(s: &mut Scene, w: &Workspace, picker: &AgentPicker, look: &Look, fonts: &mut Fonts) {
    let mut c = Canvas { s, look, fonts };
    let ui = c.ui();
    let (sw, sh) = c.s.size;
    c.s.rect(Rect::new(0.0, 0.0, sw, sh), ui.window.with_alpha(0.55), 0.0);
    c.s.hit_area(Rect::new(0.0, 0.0, sw, sh), Target::AgentPicker(Hit::Outside), "");

    let width = (sw - 48.0).clamp(280.0, WIDTH);
    let inner = width - 2.0 * PAD;
    let small = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: ui.muted };
    let agents = w.installed_agents_on(&picker.machine);
    let shown = agents.len().min(MAX_ROWS);

    let subtitle =
        look.show(sidebar::choose_agent_help(Theirs::name(&picker.pin_name), Theirs::name(&picker.machine_name)));
    let sub_lines = subtitle.split(c.wrap(small, subtitle.text(), inner));
    let sub_h = (small.size * 1.48).round();
    let height = PAD + 32.0 + sub_lines.len() as f32 * sub_h + 14.0 + shown as f32 * ROW_H + PAD + 1.0 + FOOTER_H;
    let card = Rect::new(((sw - width) / 2.0).round(), (sh * 0.14).clamp(16.0, 110.0).round(), width, height);
    c.s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 14.0);
    c.s.hit_area(card, Target::AgentPicker(Hit::Card), "");

    let x = card.x + PAD;
    let mut y = card.y + PAD;
    draw_title(&mut c, Rect::new(x, y, inner, 26.0));
    y += 32.0;
    for line in sub_lines {
        c.text(Rect::new(x, y, inner, sub_h), small, line);
        y += sub_h;
    }
    draw_rows(&mut c, &agents, picker.selected, Rect::new(x, y + 14.0, inner, 0.0));
    draw_footer(&mut c, Rect::new(card.x, card.bottom() - FOOTER_H, card.w, FOOTER_H));
}

fn draw_title(c: &mut Canvas, row: Rect) {
    let ui = c.ui();
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 16.0 / 13.0, colour: ui.text };
    c.text(row, set, c.look.show(sidebar::choose_agent()));
    let close = Rect::new(row.right() - 24.0, row.y + 1.0, 24.0, 24.0);
    let hovered = matches!(c.look.hover, Some(Target::AgentPicker(Hit::Close)));
    c.s.rect(close, if hovered { ui.selected } else { over(ui.text.with_alpha(0.08), ui.dialog) }, 12.0);
    let (cx, cy, r) = (close.x + 12.0, close.y + 12.0, 4.0);
    let colour = if hovered { ui.text } else { ui.label };
    c.s.line((cx - r, cy - r), (cx + r, cy + r), 1.4, colour);
    c.s.line((cx - r, cy + r), (cx + r, cy - r), 1.4, colour);
    c.s.hit_area(close, Target::AgentPicker(Hit::Close), c.look.show(words::cancel()));
}

fn draw_rows(c: &mut Canvas, agents: &[&crate::model::catalog::Entry], selected: usize, at: Rect) {
    let ui = c.ui();
    let mut y = at.y;
    for (i, entry) in agents.iter().take(MAX_ROWS).enumerate() {
        let row = Rect::new(at.x, y, at.w, ROW_H);
        let target = Target::AgentPicker(Hit::Pick(i));
        let hovered = c.look.hover.as_ref() == Some(&target);
        menu_look::row(c.s, ui, row, Lit::of(i == selected, hovered));
        let icon = Rect::new(row.x + 8.0, row.y + (ROW_H - 16.0) / 2.0, 16.0, 16.0);
        mark(c.s, c.fonts, c.look, &entry.mark, icon);
        let set = Type {
            face: Face::UiMedium,
            size: c.look.ui_size,
            colour: if i == selected || hovered { ui.text } else { ui.secondary },
        };
        let name = c.look.show(Theirs::name(&entry.name));
        c.fitted_shown(Rect::new(icon.right() + 10.0, row.y, (row.w - 40.0).max(0.0), ROW_H), set, name);
        c.s.hit_area(row, target, c.look.show(sidebar::choose_and_start(Theirs::name(&entry.name))));
        y += ROW_H;
    }
}

fn draw_footer(c: &mut Canvas, area: Rect) {
    let ui = c.ui();
    c.s.rect(Rect::new(area.x, area.y, area.w, 1.0), ui.border, 0.0);
    let size = c.look.ui_size * 11.5 / 13.0;
    let label = c.look.show(sidebar::use_most_used());
    let target = Target::AgentPicker(Hit::MostUsed);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let btn_set = Type { face: Face::UiMedium, size, colour: if hovered { ui.text } else { ui.secondary } };
    let tw = c.measure(btn_set, label.text());
    let btn = Rect::new(area.x + PAD, area.y + (area.h - 28.0) / 2.0, (tw + 20.0).ceil(), 28.0);
    c.s.boxed(btn, if hovered { ui.selected } else { ui.field }, ui.button_border, 1.0, 7.0);
    c.text(Rect::new(btn.x + ((btn.w - tw) / 2.0).round(), btn.y, tw, btn.h), btn_set, label);
    c.s.hit_area(btn, target, c.look.show(sidebar::use_most_used_help()));

    let hint = c.look.show(sidebar::picker_keys());
    let hint_set = Type { face: Face::Ui, size, colour: ui.label };
    let hw = c.measure(hint_set, hint.text());
    c.text(Rect::new(area.right() - PAD - hw, area.y, hw, area.h), hint_set, hint);
}

impl App {
    /// Handle a click while the preferred agent picker is open.
    pub(super) fn agent_picker_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        if button != yori_vt::MouseButton::Left {
            return;
        }
        match target {
            Target::AgentPicker(Hit::Card) => {}
            Target::AgentPicker(Hit::Pick(i)) => self.finish_agent_picker(Some(*i)),
            Target::AgentPicker(Hit::MostUsed) => {
                if let Err(why) = self.workspace.pick_most_used_agent() {
                    self.workspace.say(why);
                }
            }
            _ => self.workspace.close_agent_picker(),
        }
        self.redraw();
    }

    /// Handle keys while the preferred agent picker is open.
    pub(super) fn agent_picker_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            return;
        }
        match press.chord_key() {
            Some("escape") => self.workspace.close_agent_picker(),
            Some("up") => self.workspace.step_agent_picker(-1),
            Some("down") => self.workspace.step_agent_picker(1),
            Some("enter") => self.finish_agent_picker(None),
            _ => {}
        }
        self.redraw();
    }

    fn finish_agent_picker(&mut self, index: Option<usize>) {
        match self.workspace.pick_preferred_agent(index) {
            Ok(id) => {
                let _ = self.save_setting("agent", toml::Value::String(id));
            }
            Err(why) => self.workspace.say(why),
        }
    }
}
