//! The warning a machine only its relay reaches gets instead of being
//! turned off (the `RelayToggle` board's alert): over the
//! window, ringed in amber, saying why it stays on, closed by "Keep it on",
//! its close button or a click outside.

use super::{text, wrap};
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
    let relay = m.relay_at().map_or("its relay", |r| r.shown.as_str());
    let paragraphs = [
        format!(
            "{} was added with a y1: address, and this home has no address to dial it at: it’s reached through {relay} \
             alone.",
            m.name
        ),
        format!(
            "Turned off, this device couldn’t reach {} at all, and so couldn’t turn it back on. So it stays on.",
            m.name
        ),
        format!(
            "It can be turned off from a device that reaches {} at one of its addresses, such as one on its network.",
            m.name
        ),
    ];
    let lines: Vec<Vec<String>> = paragraphs.iter().map(|p| wrap(fonts, Face::Ui, size, p, inner)).collect();
    let body: f32 = lines.iter().map(|l| l.len() as f32 * LINE).sum::<f32>() + 10.0 * 2.0;
    let height = PAD + 32.0 + 16.0 + body + 16.0 + BUTTON + PAD;
    let card = Rect::new(((sw - width) / 2.0).round(), (sh * 0.19).min(170.0).round(), width, height);
    s.boxed(card, ui.dialog, ui.warning, 1.0, 18.0);
    s.hit_area(card, Target::KeepRelayOn, "");
    let (x, mut y) = (card.x + PAD, card.y + PAD);
    s.rect(Rect::new(x, y, 32.0, 32.0), ui.warning.with_alpha(0.14), 16.0);
    text(s, fonts, Face::UiSemibold, size * 1.2, x + 12.0, y, 32.0, ui.warning, "!".into());
    let title = format!("Only its relay reaches {}", m.name);
    let title = fonts.fit(Face::UiSemibold, look.ui_size * 18.0 / 13.0, &title, inner - 32.0 - 12.0 - 40.0);
    text(s, fonts, Face::UiSemibold, look.ui_size * 18.0 / 13.0, x + 44.0, y, 32.0, ui.text, title);
    let close = Rect::new(card.right() - PAD - 32.0, y, 32.0, 32.0);
    s.rect(close, ui.selected, 16.0);
    text(s, fonts, Face::Ui, size, close.x + 11.0, close.y, 32.0, ui.secondary, "✕".into());
    s.hit_area(close, Target::KeepRelayOn, "Close");
    y += 32.0 + 16.0;
    for (i, paragraph) in lines.into_iter().enumerate() {
        let colour = if i == 2 { ui.label } else { ui.secondary };
        for line in paragraph {
            text(s, fonts, Face::Ui, size, x, y, LINE, colour, line);
            y += LINE;
        }
        y += 10.0;
    }
    let label = "Keep it on";
    let bw = fonts.measure(Face::UiSemibold, size, label) + 36.0;
    let button = Rect::new(card.right() - PAD - bw, card.bottom() - PAD - BUTTON, bw, BUTTON);
    s.rect(button, ui.accent, BUTTON / 2.0);
    text(s, fonts, Face::UiSemibold, size, button.x + 18.0, button.y, BUTTON, ui.text_on_accent, label.into());
    s.hit_area(button, Target::KeepRelayOn, label);
}
