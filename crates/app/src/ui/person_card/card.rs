//! A person's card: their avatar (28 px, as the avatar clicked draws it)
//! and name, the line of who they are and whether they're here, their
//! key; for an Owner looking at a member, the role choice and "Remove
//! from api…" (asked first, with the daemon's preview), as the Share
//! dialog has them; the daemon's last refusal, and why nothing takes a
//! click while the machine can't be asked.

use super::{PAD, WIDTH};
use crate::language::messages::sharing;
use crate::language::{Shown as ShownWords, Theirs};
use crate::model::layout::Rect;
use crate::model::person_card::{Controls, Drawn, Hit, PersonCard, Shown, Stage};
use crate::model::presence::called;
use crate::model::share::Removing;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Item, Look, Scene, Target, baseline};
use crate::ui::share::button::{Style, Words, button};
use crate::ui::share::role_choice::{RoleChoice, role_choice};
use crate::ui::share::wrap::wrap_shown;
use crate::ui::text::{Face, Fonts};
use yori_client::{Role, Untrusting};

/// The avatar's size.
const AVATAR: f32 = 28.0;
/// A button's height, as the Share dialog's.
const BUTTON: f32 = 32.0;

/// Where the card's content goes: its left and right edges, and how far
/// down it has got.
struct Column {
    left: f32,
    right: f32,
    y: f32,
}

/// Draw the window's card with its left edge at `x` and its top at 0: how
/// tall it is, or `None` once whom it is of isn't drawn at its place.
pub(super) fn draw(
    s: &mut Scene,
    w: &Workspace,
    card: &PersonCard,
    look: &Look,
    fonts: &mut Fonts,
    x: f32,
) -> Option<f32> {
    let (drawn, shown) = w.person_card_shown()?;
    let mut at = Column { left: x + PAD, right: x + WIDTH - PAD, y: PAD };
    who(s, look, fonts, &shown, &mut at);
    controls(s, look, fonts, (card, &drawn, &shown), &mut at);
    if let Some(said) = &card.said {
        at.y += 8.0;
        lines(s, fonts, (look.ui_size * 12.0 / 13.0, look.theme.ui.needs_you_text), &look.show(said.clone()), &mut at);
    }
    Some(at.y + PAD)
}

/// The avatar and name, then the line and the key under them.
fn who(s: &mut Scene, look: &Look, fonts: &mut Fonts, shown: &Shown, at: &mut Column) {
    let (theme, base) = (look.theme, look.ui_size);
    let small = base * 12.0 / 13.0;
    let disc = Rect::new(at.left, at.y, AVATAR, AVATAR);
    s.rect(disc, theme.members[shown.colour.min(theme.members.len() - 1)].colour, AVATAR / 2.0);
    let lw = fonts.measure(Face::UiSemibold, small, &shown.initials);
    let letters = theme.initials(shown.colour);
    let initials = look.show(Theirs::initials(&shown.initials));
    push(s, fonts, (disc.x + (AVATAR - lw) / 2.0, disc), (Face::UiSemibold, small), letters, initials);
    let nx = disc.right() + 10.0;
    let name = fonts.fit_shown(Face::UiSemibold, base, look.show(shown.name.clone()), at.right - nx);
    push(s, fonts, (nx, disc), (Face::UiSemibold, base), theme.ui.text, name);
    at.y += AVATAR + 8.0;
    lines(s, fonts, (small, theme.ui.secondary), &look.show(shown.line.clone()), at);
    let key = fonts.fit_shown(Face::Mono, small, look.show(shown.key.clone()), at.right - at.left);
    let row = Rect::new(at.left, at.y, 0.0, (small * 1.5).round());
    push(s, fonts, (at.left, row), (Face::Mono, small), theme.ui.label, key);
    at.y += row.h;
}

/// The member controls, for an Owner looking at a member: the role choice
/// and Remove, or the question Remove asks; dimmed with why.
fn controls(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    (card, drawn, shown): (&PersonCard, &Drawn, &Shown),
    at: &mut Column,
) {
    let Controls::Member { role, dimmed } = &shown.controls else { return };
    let small = look.ui_size * 12.0 / 13.0;
    at.y += 12.0;
    match &card.stage {
        Stage::Asking(preview) => asking(s, look, fonts, (drawn, shown, preview, dimmed.is_none()), at),
        stage => {
            let live = dimmed.is_none() && *stage == Stage::Shown;
            choices(s, look, fonts, (drawn, shown, *role, stage, live), at);
        }
    }
    if let Some(why) = dimmed {
        at.y += 8.0;
        lines(s, fonts, (small, look.theme.ui.label), &look.show(why.clone()), at);
    }
}

/// The question Remove asks, from the daemon's preview, with "Remove kai
/// from api" and "Keep": waiting, taking no click, while the machine
/// can't be asked (`live` false).
fn asking(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    (drawn, shown, preview, live): (&Drawn, &Shown, &Untrusting, bool),
    at: &mut Column,
) {
    let ui = &look.theme.ui;
    let removing = Removing { who: drawn.key.to_string(), preview: preview.clone() };
    lines(s, fonts, (look.ui_size, ui.needs_you_text), &look.show(removing.text(&shown.session)), at);
    at.y += 8.0;
    let (remove, keep) = if live { (Style::Danger, Style::Plain) } else { (Style::PlainWaiting, Style::PlainWaiting) };
    let name = || called(&drawn.name);
    let words = Words::one(sharing::remove_from(name(), Theirs::name(&shown.session)));
    let hit = Target::PersonCard(Hit::ConfirmRemove);
    let rm = button(s, look, fonts, (at.right, at.y), &words, hit, remove);
    let hit = Target::PersonCard(Hit::Keep);
    let words = Words::named(sharing::keep(), sharing::keep_who(name()));
    button(s, look, fonts, (rm.x - 8.0, at.y), &words, hit, keep);
    at.y += BUTTON;
}

/// The role choice ("Changing…" before it while one waits) and "Remove
/// from api…", taking clicks only while `live`.
fn choices(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    (drawn, shown, role, stage, live): (&Drawn, &Shown, Role, &Stage, bool),
    at: &mut Column,
) {
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.0 / 13.0;
    let target = |role| Target::PersonCard(Hit::Role(role));
    let choice = RoleChoice { name: &called(&drawn.name), chosen: role, target: &target, live };
    let left = role_choice(s, look, fonts, (at.right, at.y), &choice);
    let changing = look.show(sharing::changing());
    if matches!(stage, Stage::Changing { .. }) && left - at.left > fonts.measure(Face::Ui, small, changing.text()) {
        push(s, fonts, (at.left, Rect::new(at.left, at.y, 0.0, BUTTON)), (Face::Ui, small), ui.label, changing);
    }
    at.y += BUTTON + 8.0;
    let session = || Theirs::name(&shown.session);
    let name = sharing::remove_who_card(called(&drawn.name), session());
    let words = Words::named(sharing::remove_card(session()), name);
    let style = if live { Style::Danger } else { Style::PlainWaiting };
    button(s, look, fonts, (at.right, at.y), &words, Target::PersonCard(Hit::Remove), style);
    at.y += BUTTON;
}

/// `t` wrapped to the column, in `size` and `colour`, from its `y` down.
fn lines(s: &mut Scene, fonts: &mut Fonts, (size, colour): (f32, Rgba), t: &ShownWords, at: &mut Column) {
    let h = (size * 1.5).round();
    for l in wrap_shown(fonts, Face::Ui, size, t, at.right - at.left) {
        push(s, fonts, (at.left, Rect::new(at.left, at.y, 0.0, h)), (Face::Ui, size), colour, l);
        at.y += h;
    }
}

/// One run of text at `x`, centred in `line`'s height.
fn push(
    s: &mut Scene,
    fonts: &Fonts,
    (x, line): (f32, Rect),
    (face, size): (Face, f32),
    colour: Rgba,
    text: ShownWords,
) {
    s.items.push(Item::Text {
        x: x.round(),
        baseline: baseline(fonts, face, size, line.y, line.h),
        face,
        size,
        spacing: 0.0,
        colour,
        text,
    });
}
