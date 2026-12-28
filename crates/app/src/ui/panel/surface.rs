use super::*;
use crate::language::{
    Message, Said, Shown, Theirs,
    messages::extensions as says,
    messages::words::{self, joined},
};
use crate::model::blocks::EXTENSION_WIDTH;
use crate::panel::protocol::Component;
use crate::ui::text::wrap::rows;
mod controls;
pub(in crate::ui) mod extensions;
mod permissions;
fn button(c: &mut Canvas, rect: Rect, hit: Hit, label: impl Into<Said>, panel: &Panel) {
    let label = c.look.show(label);
    let ui = c.ui();
    let target = Target::Panel(panel.generation, hit);
    let primary = hit == panel.primary();
    let (fill, colour) = if primary {
        (ui.accent, ui.text_on_accent)
    } else if c.look.hover.as_ref() == Some(&target) {
        (ui.selected, ui.text)
    } else {
        (ui.pane, ui.secondary)
    };
    c.s.rect(rect, fill, 6.0);
    let set = Type { face: Face::UiMedium, size: c.look.ui_size, colour };
    c.fitted_shown(Rect { x: rect.x + BUTTON_PAD, w: rect.w - 2.0 * BUTTON_PAD, ..rect }, set, label.clone());
    let description = control_label(c.look, panel, hit, label);
    c.s.hit_area(rect, target, description);
}

/// Between a button's sides and its words.
const BUTTON_PAD: f32 = 12.0;

/// How wide a button is with `label` on it, `least` or more.
fn button_width(c: &mut Canvas, label: Message, least: f32) -> f32 {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size, colour: c.ui().text };
    let label = c.look.show(label);
    (c.measure(set, label.text()).ceil() + 2.0 * BUTTON_PAD).max(least)
}

/// What a control is called: nothing beside the panes, where what an
/// extension shows stays out of automation.
fn control_label(look: &Look, panel: &Panel, hit: Hit, label: Shown) -> Shown {
    if panel.browser.open {
        return label;
    }
    if !fixture() {
        return Shown::default();
    }
    if let (Hit::Button(_, id), Stage::Ready(_, view)) = (hit, &panel.stage) {
        for c in &view.components {
            let group = match c {
                Component::List { label, items } if items.iter().any(|i| i.id == id) => Some(label),
                Component::Columns { lists } | Component::Board { lists, .. } => {
                    lists.iter().find(|l| l.items.iter().any(|i| i.id == id)).map(|l| &l.label)
                }
                _ => None,
            };
            if let Some(name) = group {
                return look.show(joined(Theirs::name(name), Theirs::name(label.text())));
            }
        }
    }
    label
}

const PAD: f32 = 14.0;
const STEP: f32 = 34.0;

fn storage_hint(panel: &Panel) -> Message {
    if panel.allowed(Scope::Storage) { says::saves_here() } else { says::memory_only() }
}

/// `words` from `row` down, over as many lines as they need: where the last
/// one ends.
fn paragraph(c: &mut Canvas, mut row: Rect, set: Type, words: impl Into<Said>) -> f32 {
    let words = c.look.show(words);
    for line in c.wrap(set, &words, row.w) {
        c.text(row, set, line);
        row.y += PARAGRAPH_LINE;
    }
    row.bottom() - PARAGRAPH_LINE
}
const PARAGRAPH_LINE: f32 = 22.0;

/// The running extension at the right of its `slot`. Its card reaches out of
/// it: 2 px into the gap under the tab strip, and as far to the left as its
/// width takes it, which a theme's gap can make more than the slot's.
pub(in crate::ui) fn draw(s: &mut Scene, panel: &Panel, slot: Rect, look: &Look, fonts: &mut Fonts) {
    if !panel.side_visible() {
        return;
    }
    let mut c = Canvas { s, look, fonts };
    let ui = c.ui();
    let (right, height) = (slot.right(), c.s.size.1);
    let width = EXTENSION_WIDTH.min(right);
    let card = Rect::new(right - width, 54.0, width - 10.0, height - 64.0);
    if panel.focused() {
        c.s.cursor = None;
    }
    c.s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 12.0);
    c.s.unnamed_area(card, Target::Panel(panel.generation, Hit::Background));
    let row = Rect::new(card.x + PAD, card.y + 10.0, card.w - 2.0 * PAD, 28.0);
    let set = Type { face: Face::UiMedium, size: look.ui_size, colour: ui.label };
    let left = header_buttons(&mut c, panel, row);
    if let Some(package) = panel.package() {
        let title = Type { face: Face::UiSemibold, colour: ui.text, ..set };
        let name = c.look.show(Theirs::name(&package.name));
        c.fitted_shown(Rect { w: left - row.x, ..row }, title, name);
    }
    let body = Rect { y: row.bottom() + 10.0, ..row };
    let foot = foot(&mut c, panel, Rect { y: card.bottom() - 37.0, ..row }, set);
    draw_content(&mut c, panel, body, foot - body.y, set);
}

/// The buttons at the end of `row`, each as wide as its words: where they
/// start.
fn header_buttons(c: &mut Canvas, panel: &Panel, row: Rect) -> f32 {
    let mut buttons = vec![(Hit::Hide, says::hide(), 66.0)];
    if matches!(panel.stage, Stage::Ready(..)) && !panel.removing {
        buttons.push((Hit::Remove, words::remove(), 82.0));
        buttons.push((Hit::Access, if panel.access { words::back() } else { says::access() }, 70.0));
    }
    let mut end = row.right();
    for (hit, label, least) in buttons {
        let w = button_width(c, label.clone(), least);
        button(c, Rect { x: end - w, w, ..row }, hit, label, panel);
        end -= w + 6.0;
    }
    end
}

/// The line at the panel's foot: what is wrong, or where its data goes. It
/// grows upwards: where it starts.
fn foot(c: &mut Canvas, panel: &Panel, row: Rect, set: Type) -> f32 {
    let ready = matches!(panel.stage, Stage::Ready(..));
    let warned = panel.warning().is_some() || (ready && !panel.allowed(Scope::Storage));
    let hint = panel.warning().cloned().unwrap_or_else(|| if ready { storage_hint(panel) } else { says::esc_hides() });
    let words = c.look.show(hint);
    let colour = if warned { c.ui().needs_you_text } else { c.ui().muted };
    let lines = c.wrap(set, &words, row.w);
    let mut y = row.y - lines.len().saturating_sub(1) as f32 * PARAGRAPH_LINE;
    let top = y;
    for line in lines {
        c.text(Rect { y, ..row }, Type { colour, ..set }, line);
        y += PARAGRAPH_LINE;
    }
    top
}

fn confirm(c: &mut Canvas, panel: &Panel, row: Rect, set: Type) {
    let prompt = if panel.recovery.is_some() {
        says::discard_draft_question()
    } else if panel.allowed(Scope::Storage) {
        says::remove_question()
    } else {
        says::discard_unsaved_question()
    };
    paragraph(c, row, set, prompt);
    button(c, Rect { y: row.y + 2.0 * STEP, ..row }, Hit::ConfirmRemoval, says::confirm_removal(), panel);
    button(c, Rect { y: row.y + 3.0 * STEP, ..row }, Hit::Cancel, words::cancel(), panel);
}
/// The panel's own part, from `body` down, `room` high.
fn draw_content(c: &mut Canvas, panel: &Panel, body: Rect, room: f32, set: Type) {
    let row = body;
    if panel.removing {
        confirm(c, panel, row, set);
        return;
    }
    match &panel.stage {
        Stage::Ready(..) if panel.access => permissions::draw(c, panel, body, set),
        Stage::Ready(_, view) => controls::draw(c, panel, Rect { h: room, ..body }, view),
        Stage::Stopped(why) => permissions::recover(c, panel, body, set, why),
        Stage::Pending(_) => {
            paragraph(c, body, set, words::working());
        }
        // Settings shows the way there.
        Stage::Closed | Stage::Install(_) | Stage::Checking(_) | Stage::Review | Stage::RemoveInstalled => {}
    }
}

fn editor(c: &mut Canvas, panel: &Panel, rect: Rect, field: Field, content: (Said, &str, bool)) {
    let ui = c.ui();
    let focused = panel.focus == Some(field);
    let (label, text, multiline) = content;
    let label = c.look.show(label);
    let hit = Hit::Edit(field);
    c.s.hit_area(rect, Target::Panel(panel.generation, hit), control_label(c.look, panel, hit, label.clone()));
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour: ui.text };
    let caption = matches!(field, Field::Input(_)) && rect.h >= 54.0;
    let rect = if caption {
        c.fitted_shown(Rect { h: 20.0, ..rect }, Type { colour: ui.secondary, ..set }, label.clone());
        Rect { y: rect.y + 20.0, h: rect.h - 20.0, ..rect }
    } else {
        rect
    };
    c.s.boxed(rect, ui.pane, if focused { ui.focus } else { ui.dialog_border }, 1.0, 6.0);
    let mut row = Rect { x: rect.x + 9.0, y: rect.y + 5.0, w: rect.w - 18.0, h: 21.0 };
    if text.is_empty() && !caption {
        c.fitted_shown(row, Type { colour: ui.muted, ..set }, label);
    }
    let cursor = if focused { panel.cursor.min(text.len()) } else { 0 };
    let lines = if multiline {
        rows(text, |value| c.measure(set, &text[value]) <= row.w - 3.0)
    } else {
        std::iter::once(0..text.len()).collect()
    };
    let line = lines.partition_point(|range| range.start <= cursor).saturating_sub(1);
    let visible = ((rect.h - 8.0) / row.h).max(1.0) as usize;
    let start = (line + 1).saturating_sub(visible);
    for (i, range) in lines.iter().enumerate().skip(start).take(visible) {
        let value = text[range.clone()].trim_end_matches('\n');
        if focused && i == line {
            active_line(c, row, set, value, &text[range.start..cursor]);
        } else {
            let value = c.look.show(Theirs::typed(value));
            c.fitted_shown(row, set, value);
        }
        row.y += row.h;
    }
}

fn active_line(c: &mut Canvas, row: Rect, set: Type, value: &str, prefix: &str) {
    let offsets: Vec<_> = prefix.char_indices().map(|(i, _)| i).chain([prefix.len()]).collect();
    let start = offsets.partition_point(|&i| c.measure(set, &prefix[i..]) > row.w - 18.0);
    let offset = offsets[start.min(offsets.len() - 1)];
    let end = c.look.show(Theirs::typed(&value[offset..]));
    c.fitted_shown(row, set, end);
    let x = row.x + c.measure(set, &prefix[offset..]);
    c.s.rect(Rect::new(x, row.y + 1.0, 1.5, row.h - 2.0), c.ui().accent, 0.0);
}
