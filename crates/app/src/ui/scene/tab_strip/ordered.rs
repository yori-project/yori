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
        if self.look.theme.chrome.is_some() {
            self.strip = self.strip.inset(0., chrome::STRIP_PADDING, 0., 0.);
        }
        self.s.unnamed_area(self.band, Target::MoveWindow);
        let (mut pieces, mut lift) =
            if order.contains(&Part::Tabs) { self.natural_pieces() } else { (Pieces::default(), None) };
        let (controls, slots) = self.ordered_slots(order, &pieces, lift.as_ref());
        for (part, slot) in slots {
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

    fn ordered_slots(
        &mut self,
        order: &[Part],
        pieces: &Pieces,
        lift: Option<&lifting::Lift>,
    ) -> (Controls, Vec<(Part, Rect)>) {
        // The lifted tab's landing gap takes the same width wherever it moves.
        let mut sizes = std::borrow::Cow::Borrowed(pieces.sizes.as_slice());
        if let Some(lift) = lift {
            sizes.to_mut().push(strip::Piece::Tab { natural: lift.width });
        }
        let controls = self.controls(order, &sizes);
        let room = controls.jump.room;
        // An empty window needs a drop target before a foreign drag starts.
        let tabs = if sizes.is_empty() { room } else { strip::place(&sizes, room, 0., None).content.min(room) };
        let slots = bar_row::slots(self.strip, order, |part| match part {
            Part::Tabs => tabs,
            Part::Jump => controls.jump.width,
            Part::QuickActions => controls.quick.width,
            Part::Mic => controls.mic.width,
            _ => fixed(part),
        });
        (controls, slots)
    }

    fn controls(&mut self, order: &[Part], sizes: &[strip::Piece]) -> Controls {
        let (label, full) = if order.contains(&Part::Jump) { self.jump_label() } else { (String::new(), 0.) };
        let mic =
            if order.contains(&Part::Mic) { mic_pill::plan(self.w, self.look, self.fonts) } else { mic_pill::hidden() };
        let resting = strip::resting(sizes);
        let fixed: f32 = order.iter().map(|&p| bar_row::spaced(fixed(p))).sum();
        let strip_w = self.strip.w - fixed - bar_row::spaced(mic.width);
        let jump_gap = if full > 0. { strip::GAP } else { 0. };
        let tabs_gap = if order.contains(&Part::Tabs) { strip::GAP } else { 0. };
        let quick = if order.contains(&Part::QuickActions) {
            let budget = StripBudget { strip_w, resting, jump_full: full, other_controls: jump_gap + tabs_gap };
            top_bar_actions::plan(self.w, self.look, self.fonts, budget)
        } else {
            top_bar_actions::empty_plan()
        };
        let left = strip_w + strip::GAP - bar_row::spaced(quick.width) - jump_gap - tabs_gap;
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
                self.w,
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
