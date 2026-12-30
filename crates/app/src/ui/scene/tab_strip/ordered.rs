//! A custom strip keeps scrolling and dragging inside the tabs' own slot.
use super::*;
use crate::model::blocks::LayoutPiece as Part;
use crate::ui::{bar_row, canvas::Canvas, jump};

struct Controls {
    jump: JumpBox,
    mic: MicPillPlan,
    quick: TopBarPlan,
}

impl TabStrip<'_, '_> {
    pub(super) fn draw_ordered(&mut self, order: &[Part], under: usize) {
        if self.strip.h < size::TAB {
            return;
        }
        chrome::strip_card(self.s, self.look, under, self.band, self.band.right() - chrome::STRIP_PADDING);
        self.s.unnamed_area(self.band, Target::MoveWindow);
        let (mut pieces, mut lift) =
            if order.contains(&Part::Tabs) { self.natural_pieces() } else { (Pieces::default(), None) };
        let controls = self.controls(order, &pieces);
        let room = controls.jump.room;
        // A lifted tab still needs a landing area even if the strip is now empty.
        let tabs = if self.look.dragging.is_some() {
            room
        } else {
            strip::place(&pieces.sizes, room, 0., None).content.min(room)
        };
        let measure = |part| match part {
            Part::Tabs => tabs,
            Part::Jump => controls.jump.width,
            Part::QuickActions => controls.quick.width,
            Part::Mic => controls.mic.width,
            _ => fixed(part),
        };
        for (part, slot) in bar_row::slots(self.strip, order, measure) {
            if part == Part::Tabs {
                self.s.strip_row = Some(slot);
                self.strip = slot;
                self.band.x = slot.x;
                self.paint_tabs(std::mem::take(&mut pieces), lift.take(), slot.w);
            } else {
                self.draw_control(part, Rect { y: self.ty, h: size::TAB, ..slot }, &controls);
            }
        }
    }

    fn controls(&mut self, order: &[Part], pieces: &Pieces) -> Controls {
        let (label, full) = if order.contains(&Part::Jump) { self.jump_label() } else { (String::new(), 0.) };
        let mic =
            if order.contains(&Part::Mic) { mic_pill::plan(self.w, self.look, self.fonts) } else { mic_pill::hidden() };
        let resting = strip::resting(&pieces.sizes);
        let fixed: f32 = order.iter().copied().map(fixed).sum();
        let strip_w = (self.strip.w - fixed - mic.width).max(0.);
        let quick = if order.contains(&Part::QuickActions) {
            let budget = StripBudget { strip_w, resting, jump_full: full, other_controls: 0. };
            top_bar_actions::plan(self.w, self.look, self.fonts, budget)
        } else {
            top_bar_actions::empty_plan()
        };
        let left = strip_w - quick.width;
        let width = if resting + full <= left { full } else { strip::JUMP_ICON.min(full) };
        let jump = JumpBox { label, full, width, room: (left - width).max(0.) };
        Controls { jump, mic, quick }
    }

    fn draw_control(&mut self, part: Part, at: Rect, controls: &Controls) {
        let jump = &controls.jump;
        match part {
            Part::NewTab => {
                self.draw_new_tab(at.x);
            }
            Part::QuickActions => top_bar_actions::draw_at(self.s, self.look, self.fonts, &controls.quick, at),
            Part::Jump => jump::button(
                self.s,
                self.look,
                self.fonts,
                jump::Button {
                    at,
                    search_w: at.w,
                    key: &jump.label,
                    compact: at.w < jump.full,
                    mic: &mic_pill::hidden(),
                },
            ),
            Part::Mic => mic_pill::draw_standalone(self.s, self.look, self.fonts, &controls.mic, at),
            _ => bar_row::draw(
                &mut Canvas { s: self.s, look: self.look, fonts: self.fonts },
                part,
                at,
                Target::ToggleSidebar,
            ),
        }
    }
}

fn fixed(part: Part) -> f32 {
    if part == Part::NewTab { strip::PLUS } else { bar_row::width(part) }
}
