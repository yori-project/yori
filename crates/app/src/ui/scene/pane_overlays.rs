//! The cards drawn over a pane's terminal: a note at its bottom and a prompt
//! to confirm. Its own module as what is drawn over a terminal, not in it.

use super::item::Item;
use super::target::Target;
use super::{Look, Scene, baseline};
use crate::language::messages::words;
use crate::language::{Languages, Said, Shown};
use crate::model::layout::Rect;
use crate::model::pane::{Announced, Remark};
use crate::model::theme::Rgba;
use crate::model::workspace::Prompt;
use crate::ui::text::wrap::{rows, trimmed};
use crate::ui::text::{Face, Fonts};

/// `note` at the bottom of a pane's terminal: the card's
/// style, no buttons, centred, at most the pane's width less 16 px. The lines
/// drawn.
pub(super) fn note_card(s: &mut Scene, look: &Look, fonts: &mut Fonts, inner: Rect, note: &Announced) -> Vec<String> {
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.0 / 13.0;
    let room = (inner.w - 16.0 - 24.0).max(0.0);
    let lines = note_lines(fonts, look.languages, &note.says, size, room);
    let tw = lines.iter().map(|l| fonts.measure(Face::Ui, size, l.text())).fold(0.0, f32::max);
    let line_h = 18.0;
    let h = 12.0 + line_h * lines.len() as f32;
    let card = Rect::new((inner.x + (inner.w - tw - 24.0) / 2.0).round(), inner.bottom() - 8.0 - h, tw + 24.0, h);
    let (border, colour) =
        if note.needs_you { (ui.needs_you.with_alpha(0.45), ui.needs_you_text) } else { (ui.dialog_border, ui.text) };
    s.boxed(card, ui.dialog, border, 1.0, 8.0);
    for (i, line) in lines.iter().enumerate() {
        s.items.push(Item::Text {
            x: card.x + 12.0,
            baseline: baseline(fonts, Face::Ui, size, card.y + 6.0 + line_h * i as f32, line_h),
            face: Face::Ui,
            size,
            spacing: 0.0,
            colour,
            text: line.clone(),
        });
    }
    lines.iter().map(|line| line.text().to_string()).collect()
}

/// What a note saying `says` has on its lines, `room` wide: all of it on one,
/// else said shorter, else its words on one line and its action whole on the
/// next, or, with no action, at most two lines of the words.
fn note_lines(fonts: &mut Fonts, languages: &Languages, says: &Remark, size: f32, room: f32) -> Vec<Shown> {
    let whole = languages.show(&says.whole());
    let short = says.whole_short().map(|short| languages.show(&short));
    for line in std::iter::once(&whole).chain(&short) {
        if fonts.measure(Face::Ui, size, line.text()) <= room {
            return vec![line.clone()];
        }
    }
    if let Some(offer) = &says.offer {
        let words = languages.show(says.short.as_ref().unwrap_or(&says.words));
        let action = languages.show(&offer.words());
        return vec![fonts.fit_shown(Face::Ui, size, words, room), fonts.fit_shown(Face::Ui, size, action, room)];
    }
    let text = whole.text();
    let rows = rows(text, |row| fonts.measure(Face::Ui, size, text[row].trim_end()) <= room);
    let second = rows.get(1).map(|row| row.start..text.len());
    let lines = rows.first().cloned().into_iter().chain(second).map(|row| whole.part(trimmed(text, row)));
    lines.map(|line| fonts.fit_shown(Face::Ui, size, line, room)).collect()
}

/// A line of a question.
const QUESTION_LINE: f32 = 20.0;

/// The open question over `inner`: all of it, in as many lines as it takes
/// (it is read before it is confirmed), then its confirm and Cancel;
/// a dimmed confirm is drawn muted, why beside it.
pub(super) fn prompt_card(s: &mut Scene, look: &Look, fonts: &mut Fonts, inner: Rect, prompt: &Prompt) {
    let own =
        matches!(prompt.action, crate::model::workspace::Asked::InstallTailRemote { .. }).then(|| look.person_look());
    let look = own.as_deref().unwrap_or(look);
    let show = |said: &Said| look.languages.show(said);
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let width = (inner.w - 16.0).clamp(0.0, 460.0);
    let lines = fonts.wrap(Face::Ui, base, &show(&prompt.text), width - 24.0);
    let height = 56.0 + lines.len() as f32 * QUESTION_LINE;
    let card = Rect::new(inner.x + (inner.w - width) / 2.0, inner.bottom() - 8.0 - height, width, height);
    s.boxed(card, ui.selected, ui.button_border, 1.0, 7.0);
    for (n, line) in lines.into_iter().enumerate() {
        s.items.push(Item::Text {
            x: card.x + 12.0,
            baseline: baseline(fonts, Face::Ui, base, card.y + 9.0 + n as f32 * QUESTION_LINE, QUESTION_LINE),
            face: Face::Ui,
            size: base,
            spacing: 0.0,
            colour: ui.text,
            text: line,
        });
    }
    let small = base * 12.0 / 13.0;
    let mut x = card.right() - 12.0;
    let yes = if prompt.dimmed.is_some() { ui.muted } else { ui.needs_you_text };
    for (label, target, colour) in
        [(show(&prompt.confirm), Target::PromptYes, yes), (look.show(words::cancel()), Target::PromptNo, ui.muted)]
    {
        let tw = fonts.measure(Face::UiMedium, small, label.text());
        let b = Rect::new(x - tw - 20.0, card.bottom() - 10.0 - 26.0, tw + 20.0, 26.0);
        let hovered = look.hover.as_ref() == Some(&target);
        s.boxed(b, if hovered { ui.button_border } else { Rgba::default() }, ui.button_border, 1.0, 7.0);
        s.items.push(Item::Text {
            x: b.x + 10.0,
            baseline: baseline(fonts, Face::UiMedium, small, b.y, 26.0),
            face: Face::UiMedium,
            size: small,
            spacing: 0.0,
            colour,
            text: label.clone(),
        });
        s.hit_area(b, target, label);
        x = b.x - 8.0;
    }
    if let Some(why) = &prompt.dimmed {
        let fitted = fonts.fit_shown(Face::Ui, small, show(why), (x - card.x - 12.0).max(0.0));
        s.items.push(Item::Text {
            x: card.x + 12.0,
            baseline: baseline(fonts, Face::Ui, small, card.bottom() - 10.0 - 26.0, 26.0),
            face: Face::Ui,
            size: small,
            spacing: 0.0,
            colour: ui.muted,
            text: fitted,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::messages::panes;

    #[test]
    fn a_note_on_two_lines_is_cut_only_where_words_are_missing() {
        let (languages, mut fonts) = (Languages::default(), Fonts::bundled());
        let says = Remark::plain(panes::detached());
        let mut lines = |room| note_lines(&mut fonts, &languages, &says, 13.0, room);
        let whole = lines(150.0);
        assert_eq!(whole.iter().map(Shown::text).collect::<Vec<_>>().join(" "), "detached: its terminal keeps running");
        assert_eq!(whole.iter().map(Shown::is_cut).collect::<Vec<_>>(), [false, false]);
        assert!(lines(60.0)[1].is_cut());
    }
}
