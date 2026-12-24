//! A card's foot: the buttons that ask before removing or leaving its
//! machine, how the last try went, and the question while it is asked.

use super::super::plan::FootPlan;
use super::super::{BUTTON, button, text};
use super::Pen;
use crate::language::messages::{machines, sharing, sidebar, words};
use crate::language::{Message, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::workspace::{CardLine, Foot, Question};
use crate::ui::scene::Target;
use crate::ui::text::Face;

impl Pen<'_, '_> {
    /// The foot: Remove… (or Leave…), or the question.
    pub(super) fn foot(&mut self, y: f32) {
        let p = self.p;
        match &p.foot {
            FootPlan::Buttons(offers, said, removing) => self.foot_buttons(y, *offers, said.as_ref(), *removing),
            FootPlan::Asking(q, lines) => self.question(y, *q, lines),
        }
    }

    /// The foot's buttons at the right (none while removing), and how the
    /// last try went, or "Removing…", at the left.
    fn foot_buttons(&mut self, y: f32, offers: Foot, said: Option<&CardLine>, removing: bool) {
        let ui = &self.look.theme.ui;
        self.s.rect(Rect::new(self.left, y, self.right - self.left, 1.0), ui.divider, 0.0);
        let y = y + 1.0 + 12.0;
        let end = if removing { self.right } else { self.asks(y, offers) };
        let note = match (said, removing) {
            (_, true) => Some((self.look.show(machines::removing()), ui.label)),
            (Some(said), false) => {
                Some((self.look.show(said.text.clone()), if said.refused { ui.needs_you_text } else { ui.label }))
            }
            (None, false) => None,
        };
        let Some((note, colour)) = note else { return };
        let fitted = self.fonts.fit_shown(Face::Ui, self.small, note, (end - self.left - 8.0).max(0.0));
        text(self.s, self.fonts, Face::Ui, self.small, self.left, y, BUTTON, colour, fitted);
    }

    /// The questions the foot offers, right to left from the card's right:
    /// where the leftmost starts.
    fn asks(&mut self, y: f32, offers: Foot) -> f32 {
        let m = self.p.m;
        let asks: &[Question] = match offers {
            Foot::Remove => &[Question::Remove],
            Foot::Leave => &[Question::Leave],
            Foot::LeaveOrRemoveAnyway => &[Question::Leave, Question::RemoveAnyway],
        };
        let mut end = self.right;
        for q in asks.iter().rev() {
            let (label, name) = ask_words(*q, &m.name);
            let target = Target::CardAsk(m.id.clone(), *q);
            let b = button(
                self.s,
                self.look,
                self.fonts,
                end,
                y,
                self.look.show(label),
                target,
                self.look.show(name),
                false,
            );
            end = b.x - 8.0;
        }
        end
    }

    /// The card's foot turned into the question `q`, in the needs-you
    /// colour: its `lines`, then its answer and Cancel.
    fn question(&mut self, y: f32, q: Question, lines: &[Shown]) {
        let (look, rect) = (self.look, self.rect);
        let ui = &look.theme.ui;
        let band = Rect::new(rect.x + 1.0, y, rect.w - 2.0, rect.bottom() - y - 1.0);
        self.s.rect(band, ui.needs_you.with_alpha(0.07), 11.0);
        self.s.rect(Rect::new(rect.x + 1.0, y, rect.w - 2.0, 1.0), ui.needs_you.with_alpha(0.35), 0.0);
        let mut y = y + 12.0;
        for line in lines {
            text(self.s, self.fonts, Face::Ui, look.ui_size, self.left, y, 20.0, ui.text, line.clone());
            y += 20.0;
        }
        y += 10.0;
        let confirm = look.show(q.confirm());
        let machine = Theirs::name(&self.p.m.name);
        let name = look.show(match q {
            Question::Remove | Question::RemoveAnyway => sharing::remove_who(machine),
            Question::Leave => machines::leave_confirm(machine),
        });
        let b = button(self.s, look, self.fonts, self.right, y, confirm, Target::CardConfirm, name, true);
        let cancel = look.show(words::cancel());
        button(self.s, look, self.fonts, b.x - 8.0, y, cancel.clone(), Target::CardCancel, cancel, false);
    }
}

/// What a foot's button that asks `q` says, and what it is called, for the
/// machine `name`.
fn ask_words(q: Question, name: &str) -> (Message, Message) {
    let name = Theirs::name(name);
    match q {
        Question::Remove => (machines::remove(), machines::remove_machine(name)),
        Question::Leave => (sidebar::leave(), machines::leave_machine(name)),
        Question::RemoveAnyway => (machines::remove_anyway(), machines::remove_machine_anyway(name)),
    }
}
