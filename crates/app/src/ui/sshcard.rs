//! The SSH address card, drawn over the window: what a pin
//! of a machine with no SSH address opens from its editor button, and
//! `machine.set-ssh`: it is Jump anywhere's card (the dialog's scrim,
//! card, border and radius) holding the Connect screen's SSH address
//! field and its suggestions from `~/.ssh/config`, with a footer that says how
//! to go on, as Jump anywhere's does.

use super::scene::{Item, Look, Scene, Target, baseline, over};
use super::text::{Face, Fonts};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::{SshCard, Workspace};

/// The card's padding.
const PAD: f32 = 20.0;
/// The field's height (the Connect screen's).
const FIELD: f32 = 40.0;
/// A suggestion's height.
const CHIP: f32 = 24.0;
/// The footer's height (Jump anywhere's).
const FOOTER: f32 = 52.0;

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(s: &mut Scene, fonts: &Fonts, face: Face, size: f32, x: f32, y: f32, h: f32, colour: Rgba, t: String) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t.into(),
    });
}

/// `t` broken into lines at most `width` wide, at spaces.
fn wrap(fonts: &mut Fonts, face: Face, size: f32, t: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in t.split(' ') {
        let tried = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && fonts.measure(face, size, &tried) > width {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = tried;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.into_iter().map(|l| fonts.fit(face, size, &l, width)).collect()
}

/// What the card says it's for, under its title.
fn about(w: &Workspace, card: &SshCard) -> String {
    let editor = w.pin_editor(&card.machine).map(|(e, _)| e.name.clone());
    match editor {
        Some(editor) => format!(
            "How this machine reaches {} over SSH to open its folders in {editor}: user@host, or a host from your \
             ssh config.",
            card.name
        ),
        None => format!(
            "How this machine reaches {} over SSH to open its folders in an editor: user@host, or a host from your \
             ssh config.",
            card.name
        ),
    }
}

/// What Enter does, as the footer and its button say it.
fn goes_on(w: &Workspace, card: &SshCard) -> (String, &'static str) {
    let editor = w.pin_editor(&card.machine).map(|(e, _)| e.name.clone()).unwrap_or_default();
    match card.opens.as_slice() {
        [] => ("enter to save   esc to close".into(), "Save"),
        [one] => {
            let name = crate::model::files::pin_name(one);
            (format!("enter to save and open {name} in {editor}   esc to close"), "Save and open")
        }
        many => (format!("enter to save and open {} folders in {editor}   esc to close", many.len()), "Save and open"),
    }
}

/// Draw `card` over everything (a scrim, then the card), with its hits on
/// top: a click outside closes it, a suggestion fills the field.
pub fn draw(s: &mut Scene, w: &Workspace, card: &SshCard, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let (sw, sh) = s.size;
    let base = look.ui_size;
    let small = base * 12.0 / 13.0;
    s.rect(Rect::new(0.0, 0.0, sw, sh), ui.window.with_alpha(0.55), 0.0);
    s.hit_area(Rect::new(0.0, 0.0, sw, sh), Target::SshOutside, "");
    let width = (sw - 48.0).clamp(280.0, 480.0);
    let inner = width - 2.0 * PAD;

    // Measured first, so the card is as tall as what it holds.
    let about_size = base;
    let about = wrap(fonts, Face::Ui, about_size, &about(w, card), inner);
    let about_h = (about_size * 1.5).round();
    let hosts = w.ssh_suggestions();
    // Why the last Enter was refused, that it's being saved, or what
    // becomes of the port it has.
    let port = card.had.as_ref().and_then(|h| h.port.map(|p| (h.address.clone(), p)));
    let note = match (&card.error, card.saving, port) {
        (Some(why), _, _) => Some((why.clone(), ui.needs_you_text)),
        (None, true, _) => Some(("Saving…".to_string(), ui.label)),
        (None, false, Some((had, p))) if card.text.trim() == had => {
            Some((format!("Port {p} is kept with this address."), ui.label))
        }
        (None, false, Some((_, p))) => Some((format!("Port {p} goes with a new address."), ui.label)),
        _ => None,
    };
    let note_lines = note.as_ref().map(|(t, _)| wrap(fonts, Face::Ui, small, t, inner)).unwrap_or_default();
    let note_h = (small * 1.5).round();
    let mut height = PAD + 24.0 + 8.0 + about.len() as f32 * about_h + 14.0 + 20.0 + 2.0 + FIELD;
    if !hosts.is_empty() {
        height += 8.0 + CHIP;
    }
    if !note_lines.is_empty() {
        height += 10.0 + note_lines.len() as f32 * note_h;
    }
    height += PAD + 1.0 + FOOTER;
    let card_rect = Rect::new(((sw - width) / 2.0).round(), (sh * 0.12).clamp(16.0, 96.0).round(), width, height);
    s.boxed(card_rect, ui.dialog, ui.dialog_border, 1.0, 14.0);
    s.hit_area(card_rect, Target::SshCard, "");

    let x = card_rect.x + PAD;
    let mut y = card_rect.y + PAD;
    text(s, fonts, Face::UiSemibold, base * 16.0 / 13.0, x, y, 24.0, ui.text, format!("SSH address for {}", card.name));
    y += 24.0 + 8.0;
    for line in about {
        text(s, fonts, Face::Ui, about_size, x, y, about_h, ui.muted, line);
        y += about_h;
    }
    y += 14.0;

    // The field (the Connect screen's): its label, its box, what's typed.
    text(s, fonts, Face::Ui, base, x, y, 20.0, ui.muted, "SSH address".into());
    y += 20.0 + 2.0;
    let field = Rect::new(x, y, inner, FIELD);
    s.boxed(field, ui.field, ui.accent, 1.0, 8.0);
    let mono = base;
    let room = field.w - 24.0 - 4.0;
    if card.text.is_empty() {
        let p = fonts.fit(Face::Mono, mono, "user@host", room);
        text(s, fonts, Face::Mono, mono, field.x + 12.0, field.y, field.h, ui.label, p);
    } else {
        // The end of what's typed shows, where the caret is.
        let shown = fonts.fit_tail(Face::Mono, mono, &card.text, room);
        text(s, fonts, Face::Mono, mono, field.x + 12.0, field.y, field.h, ui.text, shown);
    }
    if look.focused && !card.saving {
        let typed_w = if card.text.is_empty() { 0.0 } else { fonts.measure(Face::Mono, mono, &card.text).min(room) };
        s.rect(
            Rect::new((field.x + 12.0 + typed_w + 1.0).round(), field.y + 11.0, 1.5, field.h - 22.0),
            ui.accent,
            0.0,
        );
    }
    s.hit_area(field, Target::SshCard, "SSH address");
    y += FIELD;

    // Suggestions from ~/.ssh/config, as the Connect screen's.
    if !hosts.is_empty() {
        y += 8.0;
        let lead = "From your ssh config:";
        let lw = fonts.measure(Face::Ui, small, lead);
        text(s, fonts, Face::Ui, small, x, y, CHIP, ui.label, lead.into());
        let mut cx = x + lw + 8.0;
        let chip_fill = ui.field;
        for host in hosts {
            let hw = fonts.measure(Face::Mono, small, host) + 16.0;
            if cx + hw > x + inner {
                break;
            }
            let chip = Rect::new(cx, y, hw, CHIP);
            let target = Target::SshSuggest(host.clone());
            let fill = if look.hover.as_ref() == Some(&target) { ui.selected } else { chip_fill };
            s.boxed(chip, fill, ui.divider, 1.0, 7.0);
            text(s, fonts, Face::Mono, small, chip.x + 8.0, chip.y, chip.h, ui.secondary, host.clone());
            s.hit_area(chip, target, format!("Use {host}"));
            cx += hw + 6.0;
        }
        y += CHIP;
    }
    // Why the last Enter was refused, or that it's being saved.
    if let Some((_, colour)) = note {
        y += 10.0;
        for line in note_lines {
            text(s, fonts, Face::Ui, small, x, y, note_h, colour, line);
            y += note_h;
        }
    }
    y += PAD;

    // The footer: how to go on, and the button that does it.
    s.rect(Rect::new(card_rect.x + 1.0, y, card_rect.w - 2.0, 1.0), ui.divider, 0.0);
    y += 1.0;
    let (hint, label) = goes_on(w, card);
    let bh = 32.0;
    let face = Face::UiSemibold;
    let bw = fonts.measure(face, base, label) + 24.0;
    let button = Rect::new(card_rect.right() - PAD - bw, y + (FOOTER - bh) / 2.0, bw, bh);
    let hovered = look.hover.as_ref() == Some(&Target::SshSave);
    let fill = if card.saving {
        ui.accent.with_alpha(0.5)
    } else if hovered {
        over(ui.text.with_alpha(0.12), ui.accent)
    } else {
        ui.accent
    };
    s.rect(button, fill, 8.0);
    let tw = fonts.measure(face, base, label);
    text(s, fonts, face, base, button.x + (button.w - tw) / 2.0, button.y, button.h, ui.text_on_accent, label.into());
    s.hit_area(button, Target::SshSave, label);
    let small_hint = base * 11.5 / 13.0;
    let hint = fonts.fit(Face::Ui, small_hint, &hint, (button.x - 12.0 - x).max(0.0));
    text(s, fonts, Face::Ui, small_hint, x, y, FOOTER, ui.label, hint);
}
