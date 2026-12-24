//! The warning a machine only its relay reaches gets instead of being
//! turned off (the `RelayToggle` board's alert): over the
//! window, ringed in amber, saying why it stays on, closed by "Keep it on",
//! its close button or a click outside.

use super::{text, wrap_shown};
use crate::language::messages::{machines, sharing};
use crate::language::{Said, Theirs};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// The card's width at most (the board's), its padding, and its lines.
const WIDTH: f32 = 520.0;
const PAD: f32 = 22.0;
const LINE: f32 = 20.0;
/// "Keep it on"'s height.
const BUTTON: f32 = 36.0;

/// Draw the warning over everything, while it is open.
pub(crate) fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(m) = w.machine_settings.relay_warning.as_ref().and_then(|id| w.machines.get(id)) else { return };
    let ui = &look.theme.ui;
    let (sw, sh) = s.size;
    s.rect(Rect::new(0.0, 0.0, sw, sh), ui.window.with_alpha(0.62), 0.0);
    s.hit_area(Rect::new(0.0, 0.0, sw, sh), Target::KeepRelayOn, "");
    let width = (sw - 32.0).min(WIDTH);
    let inner = width - 2.0 * PAD;
    let size = look.ui_size * 13.5 / 13.0;
    let name = || Theirs::name(&m.name);
    let relay: Said = m.relay_at().map_or_else(|| machines::its_relay().into(), |r| Theirs::address(&r.shown).into());
    let paragraphs = [
        machines::only_relay_why(name(), Theirs::code("y1:"), relay),
        machines::only_relay_stays(name()),
        machines::only_relay_elsewhere(name()),
    ];
    let lines = paragraphs.map(|p| wrap_shown(fonts, Face::Ui, size, &look.show(p), inner));
    let body: f32 = lines.iter().map(|l| l.len() as f32 * LINE).sum::<f32>() + 10.0 * 2.0;
    let height = PAD + 32.0 + 16.0 + body + 16.0 + BUTTON + PAD;
    let card = Rect::new(((sw - width) / 2.0).round(), (sh * 0.19).min(170.0).round(), width, height);
    s.boxed(card, ui.dialog, ui.warning, 1.0, 18.0);
    s.hit_area(card, Target::KeepRelayOn, "");
    let (x, mut y) = (card.x + PAD, card.y + PAD);
    s.rect(Rect::new(x, y, 32.0, 32.0), ui.warning.with_alpha(0.14), 16.0);
    text(s, fonts, Face::UiSemibold, size * 1.2, x + 12.0, y, 32.0, ui.warning, look.show(Theirs::code("!")));
    let title = look.show(machines::only_relay(name()));
    let title = fonts.fit_shown(Face::UiSemibold, look.ui_size * 18.0 / 13.0, title, inner - 32.0 - 12.0 - 40.0);
    text(s, fonts, Face::UiSemibold, look.ui_size * 18.0 / 13.0, x + 44.0, y, 32.0, ui.text, title);
    let close = Rect::new(card.right() - PAD - 32.0, y, 32.0, 32.0);
    s.rect(close, ui.selected, 16.0);
    text(s, fonts, Face::Ui, size, close.x + 11.0, close.y, 32.0, ui.secondary, look.show(Theirs::code("✕")));
    s.hit_area(close, Target::KeepRelayOn, look.show(sharing::close()));
    y += 32.0 + 16.0;
    for (i, paragraph) in lines.into_iter().enumerate() {
        let colour = if i == 2 { ui.label } else { ui.secondary };
        for line in paragraph {
            text(s, fonts, Face::Ui, size, x, y, LINE, colour, line);
            y += LINE;
        }
        y += 10.0;
    }
    let label = look.show(machines::keep_relay_on());
    let bw = fonts.measure(Face::UiSemibold, size, label.text()) + 36.0;
    let button = Rect::new(card.right() - PAD - bw, card.bottom() - PAD - BUTTON, bw, BUTTON);
    s.rect(button, ui.accent, BUTTON / 2.0);
    text(s, fonts, Face::UiSemibold, size, button.x + 18.0, button.y, BUTTON, ui.text_on_accent, label.clone());
    s.hit_area(button, Target::KeepRelayOn, label);
}

#[cfg(test)]
mod tests;
