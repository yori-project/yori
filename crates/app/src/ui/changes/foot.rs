//! The foot of a changes view's left card: the commit message, the commit
//! button, and what the last change said.

use super::file_list::Card;
use super::sizes::Sizes;
use super::{blocks, text};
use crate::language::Theirs;
use crate::language::messages::changes;
use crate::language::messages::words;
use crate::model::changes::{Hit, List};
use crate::model::layout::Rect;
use crate::ui::canvas::Canvas;
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;
use yori_client::git::Compare;

/// A field's and a button's height.
const CONTROL: f32 = 34.0;

/// Draw the foot of `card`'s view in `foot`.
pub(super) fn draw(c: &mut Canvas, card: Card, foot: Rect) {
    c.s.rect(foot, blocks::card_fill(c.ui()), blocks::CARD_RADIUS);
    let inner = foot.inset(0.0, 12.0, 0.0, 12.0);
    let mut y = foot.y + 12.0;
    let z = Sizes::of(c.look);
    text(c.s, c.fonts, Face::Ui, z.small, inner.x, y, 18.0, c.ui().muted, c.look.show(changes::message()));
    y += 18.0 + 8.0;
    message(c, card, Rect::new(inner.x, y, inner.w, CONTROL));
    y += CONTROL + 8.0;
    commit_button(c, card, Rect::new(inner.x, y, inner.w, CONTROL));
    y += CONTROL + 6.0;
    if let Some(said) = &card.view.said {
        let ui = c.ui();
        let colour = if said.ok { ui.running } else { ui.needs_you_text };
        let t = c.fonts.fit_shown(Face::Ui, z.small, c.look.languages.show(&said.text), inner.w);
        text(c.s, c.fonts, Face::Ui, z.small, inner.x, y, 18.0, colour, t);
    }
}

/// The commit message's field, its caret while it's being written.
fn message(c: &mut Canvas, card: Card, field: Rect) {
    let (ui, z, view) = (c.ui(), Sizes::of(c.look), card.view);
    let editing = view.editing && view.compare == Compare::Uncommitted;
    c.s.boxed(field, ui.field, if editing { ui.accent } else { ui.dialog_border }, 1.0, 10.0);
    let (shown, colour) = if view.message.is_empty() && !editing {
        (c.look.show(changes::what_it_does()), ui.label)
    } else {
        // The end of a long message, so what's typed shows.
        let room = field.w - 20.0;
        let mut m = view.message.replace('\n', " ⏎ ");
        while c.fonts.measure(Face::Ui, z.base, &m) > room && !m.is_empty() {
            m.remove(0);
        }
        (c.look.show(Theirs::typed(m)), ui.text)
    };
    let sw = c.fonts.measure(Face::Ui, z.base, shown.text());
    text(c.s, c.fonts, Face::Ui, z.base, field.x + 10.0, field.y, field.h, colour, shown);
    if editing && c.look.focused {
        let x = if view.message.is_empty() { field.x + 10.0 } else { field.x + 11.0 + sw };
        c.s.rect(Rect::new(x.round(), field.y + 8.0, 1.5, field.h - 16.0), ui.accent, 0.0);
    }
    c.s.hit_area(field, Target::Changes(card.pane, Hit::Message), c.look.show(changes::message()));
}

/// The commit button: "Commit 1 staged file", or what stops a commit.
fn commit_button(c: &mut Canvas, card: Card, commit: Rect) {
    let (ui, z, view) = (c.ui(), Sizes::of(c.look), card.view);
    let label = c.look.show(if view.busy() { words::working() } else { view.commit_label() });
    let can = view.staged_count() > 0 && view.compare == Compare::Uncommitted && view.files(List::Conflicts).is_empty();
    let target = Target::Changes(card.pane, Hit::Commit);
    let fill = if !can {
        ui.accent.with_alpha(0.35)
    } else if c.look.hover.as_ref() == Some(&target) {
        over(ui.text.with_alpha(0.12), ui.accent)
    } else {
        ui.accent
    };
    c.s.rect(commit, fill, commit.h / 2.0);
    let lw = c.fonts.measure(Face::UiSemibold, z.base, label.text());
    let x = commit.x + (commit.w - lw) / 2.0;
    text(c.s, c.fonts, Face::UiSemibold, z.base, x, commit.y, commit.h, ui.text_on_accent, label.clone());
    c.s.hit_area(commit, target, label);
}
