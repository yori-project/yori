//! The strip's ends: each fades while there's more beyond it, and after
//! the tabs come `+`, the empty end that moves the window, and Jump
//! anywhere's box.

use super::{JumpBox, Laid, TabStrip};
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::Rect;
use crate::model::strip;
use crate::ui::chrome;
use crate::ui::mic_pill::MicPillPlan;
use crate::ui::scene::size;
use crate::ui::scene::target::Target;
use crate::ui::top_bar_actions::{self, StripPlace, TopBarPlan};

/// Right-end strip widgets drawn beside the `+` button.
pub(super) struct StripEnds<'a> {
    pub(super) jump: &'a JumpBox,
    pub(super) top_bar: &'a TopBarPlan,
    pub(super) mic: &'a MicPillPlan,
}

impl TabStrip<'_, '_> {
    pub(super) fn draw_new_tab(&mut self, after: f32) -> Rect {
        let look = self.look;
        let ui = &look.theme.ui;
        let plus = Rect::new(after, self.ty, strip::PLUS, strip::PLUS);
        if look.hover == Some(Target::NewTab) {
            self.s.rect(plus, ui.selected, chrome::strip_radius(look.theme));
        }
        let (cx, cy) = (plus.x + 13.0, plus.y + 13.0);
        self.s.line((cx - 4.5, cy), (cx + 4.5, cy), 1.3, ui.label);
        self.s.line((cx, cy - 4.5), (cx, cy + 4.5), 1.3, ui.label);
        self.s.new_tab = Some(plus);
        let keys = self.w.keymap.label(Command::NewTabMenu);
        self.s.hit_area(plus, Target::NewTab, look.show(with_keys(Command::NewTab.title(), keys)));
        plus
    }

    /// Each end fades when there's more beyond it.
    pub(super) fn draw_fades(&mut self, laid: &Laid) {
        const STEPS: usize = 8;
        let (placed, view) = (&laid.placed, laid.view);
        let most = (placed.content - laid.room).max(0.0);
        for (more, from_left) in [(placed.scroll > 0.5, true), (placed.scroll < most - 0.5, false)] {
            if !more {
                continue;
            }
            let step = strip::FADE / STEPS as f32;
            for k in 0..STEPS {
                let alpha = 1.0 - k as f32 / STEPS as f32;
                let x = if from_left { view.x + k as f32 * step } else { view.right() - (k + 1) as f32 * step };
                self.s.rect(
                    Rect::new(x, self.strip.y, step, size::TAB_STRIP),
                    self.look.theme.ui.window.with_alpha(alpha),
                    0.0,
                );
            }
        }
    }

    /// `+` after the tabs, the strip's card under them (`card_under`), the
    /// empty end that moves the window, top-bar quick actions, and Jump
    /// anywhere's box.
    pub(super) fn draw_end(&mut self, laid: &Laid, card_under: usize, ends: StripEnds<'_>) {
        let StripEnds { jump, top_bar, mic } = ends;
        let look = self.look;
        let after =
            (self.strip.x + laid.placed.content - laid.placed.scroll + strip::GAP).min(laid.view.right() + strip::GAP);
        let plus = self.draw_new_tab(after);
        chrome::strip_card(self.s, look, card_under, self.band, plus.right());
        // The ordinary top strip includes the space right up to the
        // window edges. A frameless layout can put its strip anywhere.
        let bounds = match self.s.kind.bar {
            crate::model::layouts::window::Bar::Shown => Rect::new(0., 0., self.w.win().window.0, self.strip.bottom()),
            crate::model::layouts::window::Bar::Hidden => self.strip,
        };
        let end = Rect { x: plus.right(), w: (bounds.right() - plus.right()).max(0.), ..bounds };
        self.s.unnamed_area(end, Target::MoveWindow);
        let pill = chrome::jump_place(look.theme, self.band, self.ty, jump.width + mic.reserved);
        top_bar_actions::draw(
            self.s,
            look,
            self.fonts,
            top_bar,
            StripPlace { band: self.band, row_y: self.ty, jump_at: pill },
        );
        crate::ui::jump::button(
            self.s,
            look,
            self.fonts,
            crate::ui::jump::Button {
                at: pill,
                search_w: jump.width,
                key: &jump.label,
                compact: jump.width < jump.full,
                mic,
            },
        );
    }
}
