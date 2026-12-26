//! A member's role choice, "Watch only" / "Can drive", the chosen half
//! filled: in the Share dialog's rows and on a person card, one look for
//! both.

use super::{BUTTON, pieces, text};
use crate::language::messages::sharing;
use crate::language::{Message, Said};
use crate::model::layout::Rect;
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};
use yori_client::Role;

/// The room beside a half's words, both sides together, and between halves.
const HALF_PAD: f32 = 20.0;
const GAP: f32 = 4.0;

/// A role choice to draw.
pub(in crate::ui) struct RoleChoice<'a> {
    /// The member's name, for each half's label: "Role of kai: Watch only".
    pub name: &'a Said,
    /// Their role now: its half is filled.
    pub chosen: Role,
    /// What a click on each half is.
    pub target: &'a dyn Fn(Role) -> Target,
    /// The halves take a click (not while a change waits, or dimmed).
    pub live: bool,
}

/// Draw `choice` with its right edge at `right` and its top at `y`: where
/// its left edge is.
pub(in crate::ui) fn role_choice(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    (right, y): (f32, f32),
    choice: &RoleChoice,
) -> f32 {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let (mut cr, under) = (right, s.items.len());
    for role in [Role::Viewer, Role::Editor] {
        let words = look.show(half(role));
        let chosen = choice.chosen == role;
        let ww = fonts.measure(Face::UiMedium, base, words.text()) + HALF_PAD;
        let rr = Rect::new(cr - ww, y, ww, BUTTON);
        let target = (choice.target)(role);
        let hovered = look.hover.as_ref() == Some(&target);
        let lift = if chosen {
            0.16
        } else if hovered {
            0.07
        } else {
            0.0
        };
        s.rect(rr, over(ui.text.with_alpha(lift), ui.field), BUTTON / 2.0);
        let colour = if chosen { ui.text } else { ui.secondary };
        text(s, fonts, Face::UiMedium, base, rr.x + HALF_PAD / 2.0, rr.y, rr.h, colour, words);
        if choice.live && !chosen {
            s.hit_area(rr, target, look.show(sharing::role_of(choice.name.clone(), half(role))));
        }
        cr = rr.x - GAP;
    }
    pieces::track(s, ui, under, Rect::new(cr + 1.0, y - 3.0, right - cr + 2.0, BUTTON + 6.0));
    cr
}

/// How wide a role choice is.
pub(in crate::ui) fn role_choice_width(fonts: &mut Fonts, look: &Look) -> f32 {
    let base = look.ui_size;
    let mut width = |role| fonts.measure(Face::UiMedium, base, look.show(half(role)).text());
    width(Role::Editor) + width(Role::Viewer) + 2.0 * (HALF_PAD + GAP)
}

/// What the half for `role` says.
fn half(role: Role) -> Message {
    match role {
        Role::Editor => sharing::can_drive(),
        _ => sharing::watch_only(),
    }
}
