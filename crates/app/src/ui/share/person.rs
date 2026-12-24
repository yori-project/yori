//! A person's row in People with access: their avatar, name and line,
//! and the controls for them. Its own module as the
//! row measured and drawn once per person.

use super::button::{Style, Words, button};
use super::hit::Hit;
use super::role_choice::{RoleChoice, role_choice, role_choice_width};
use super::wrap::wrap_shown;
use super::{AVATAR, BUTTON, text};
use crate::language::messages::{sharing, words};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::share::{self, Kind, Share};
use crate::model::theme::Rgba;
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// A person's 32 px avatar (the board's): their colour, their initials;
/// an unused invite's dashed circle (here a ring in the label's colour).
fn avatar(s: &mut Scene, look: &Look, fonts: &mut Fonts, p: &share::Person, place: Rect) {
    let theme = look.theme;
    if p.kind == Kind::Invite {
        s.boxed(place, Rgba::default(), theme.ui.label, 1.5, place.w / 2.0);
        return;
    }
    let m = theme.members[p.colour.min(theme.members.len() - 1)];
    s.rect(place, m.colour, place.w / 2.0);
    let size = look.ui_size * 12.0 / 13.0;
    let lw = fonts.measure(Face::UiSemibold, size, &p.initials);
    let initials = theme.initials(p.colour);
    text(
        s,
        fonts,
        Face::UiSemibold,
        size,
        (place.x + (place.w - lw) / 2.0).round(),
        place.y,
        place.h,
        initials,
        look.show(Theirs::initials(&p.initials)),
    );
}

/// How tall a person's row is: 48 px, more while it asks first.
pub(super) fn row_height(
    fonts: &mut Fonts,
    look: &Look,
    p: &share::Person,
    removing: Option<&Shown>,
    inner: f32,
) -> f32 {
    let base = look.ui_size;
    let line_h = (base * 1.5).round();
    let small = base * 12.0 / 13.0;
    let small_h = (small * 1.5).round();
    let text_w = (inner - AVATAR - 12.0 - controls_width(fonts, look, p)).max(80.0);
    let name = wrap_shown(fonts, Face::Ui, base, &look.show(p.called()), text_w).len() as f32 * line_h;
    let sub = wrap_shown(fonts, Face::Ui, small, &look.show(p.sub.clone()), text_w).len() as f32 * small_h;
    let mut h = (name + sub + 16.0).max(48.0);
    if let Some(t) = removing {
        h += wrap_shown(fonts, Face::Ui, base, t, inner - AVATAR - 12.0).len() as f32 * line_h + 8.0 + BUTTON + 10.0;
    }
    h
}

/// The gap before each of a member's controls.
const CONTROL_GAP: f32 = 12.0;

/// The width a row's controls take at its right.
fn controls_width(fonts: &mut Fonts, look: &Look, p: &share::Person) -> f32 {
    let base = look.ui_size;
    let mut width = |face, label| fonts.measure(face, base, look.show(label).text());
    match p.kind {
        Kind::You | Kind::Owner => width(Face::Ui, sharing::owner()) + 12.0,
        Kind::Member => {
            width(Face::UiMedium, words::remove()) + 20.0 + 2.0 * CONTROL_GAP + role_choice_width(fonts, look)
        }
        Kind::Invite => width(Face::UiMedium, sharing::revoke()) + 32.0,
    }
}

/// One person's row: their avatar, name and what they do, and at the
/// right "Owner", their role choice and "Remove", or "Revoke"; while it
/// asks first, what removing them ends and "Remove …" / "Keep".
#[allow(clippy::too_many_arguments)] // a row: where, whom, and what it asks
pub(super) fn row(
    s: &mut Scene,
    share: &Share,
    look: &Look,
    fonts: &mut Fonts,
    p: &share::Person,
    removing: Option<&Shown>,
    r: Rect,
) {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let line_h = (base * 1.5).round();
    let small = base * 12.0 / 13.0;
    let small_h = (small * 1.5).round();
    avatar(s, look, fonts, p, Rect::new(r.x, r.y + 8.0, AVATAR, AVATAR));
    let tx = r.x + AVATAR + 12.0;
    let controls = controls_width(fonts, look, p);
    let text_w = (r.w - AVATAR - 12.0 - controls).max(80.0);
    let mut y = r.y + 8.0;
    for l in wrap_shown(fonts, Face::Ui, base, &look.show(p.called()), text_w) {
        text(s, fonts, Face::Ui, base, tx, y, line_h, ui.text, l);
        y += line_h;
    }
    for l in wrap_shown(fonts, Face::Ui, small, &look.show(p.sub.clone()), text_w) {
        text(s, fonts, Face::Ui, small, tx, y, small_h, ui.muted, l);
        y += small_h;
    }
    let right = r.right();
    let by = r.y + 8.0;
    let busy = p.key.is_some_and(|k| share.is_busy(&k));
    match p.kind {
        Kind::You | Kind::Owner => {
            let owner = look.show(sharing::owner());
            let ow = fonts.measure(Face::Ui, base, owner.text());
            text(s, fonts, Face::Ui, base, right - ow, by, BUTTON, ui.muted, owner);
        }
        Kind::Invite => {
            if let Some(id) = p.invite {
                let words = Words::named(sharing::revoke(), sharing::revoke_code(Theirs::id(id.to_string())));
                button(s, look, fonts, (right, by), &words, Hit::Revoke(id), Style::Danger);
            }
        }
        Kind::Member => {
            let Some(key) = p.key else { return };
            if removing.is_none() {
                let style = if busy { Style::Waiting } else { Style::Danger };
                let words = Words::named(words::remove(), sharing::remove_who(Theirs::name(&p.name)));
                let rm = button(s, look, fonts, (right, by), &words, Hit::Remove(key), style);
                // The role choice: two halves, the chosen one filled (the
                // board's "Can drive" / "Watch only").
                let target = |role| Target::Share(Hit::MemberRole(key, role));
                let choice =
                    RoleChoice { name: &Theirs::name(&p.name).into(), chosen: p.role, target: &target, live: !busy };
                role_choice(s, look, fonts, (rm.x - CONTROL_GAP, by), &choice);
            }
            if let Some(t) = removing {
                let mut y = r.y + 8.0 + (line_h + small_h).max(32.0) + 6.0;
                for l in wrap_shown(fonts, Face::Ui, base, t, r.w - AVATAR - 12.0) {
                    text(s, fonts, Face::Ui, base, tx, y, line_h, ui.needs_you_text, l);
                    y += line_h;
                }
                y += 8.0;
                let name = || Theirs::name(&p.name);
                let words = Words::one(sharing::remove_from(name(), Theirs::name(&share.session_name)));
                let rm = button(s, look, fonts, (right, y), &words, Hit::ConfirmRemove, Style::Danger);
                let words = Words::named(sharing::keep(), sharing::keep_who(name()));
                button(s, look, fonts, (rm.x - 8.0, y), &words, Hit::Keep, Style::Plain);
            }
        }
    }
}
