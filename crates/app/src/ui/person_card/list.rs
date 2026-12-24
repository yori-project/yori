//! "+N"'s list: a row for each person past the avatars drawn there, their
//! 20 px avatar and name, each opening their card.

use super::{PAD, WIDTH};
use crate::language::messages::panes;
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::person_card::{Hit, Place};
use crate::model::presence;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Item, Look, Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};

/// A row's height.
const ROW: f32 = 28.0;
/// An avatar's size in it.
const AVATAR: f32 = 20.0;

/// Draw the list of the people past `more` with its left edge at `x` and
/// its top at 0: how tall it is, or `None` with nobody past it now.
pub(super) fn draw(s: &mut Scene, w: &Workspace, more: &Place, look: &Look, fonts: &mut Fonts, x: f32) -> Option<f32> {
    let people = w.more_people(more);
    if people.is_empty() {
        return None;
    }
    let theme = look.theme;
    let base = look.ui_size;
    let tiny = base * 9.0 / 13.0;
    let mut y = PAD / 2.0;
    for (of, a) in people {
        let row = Rect::new(x + PAD / 2.0, y, WIDTH - PAD, ROW);
        let target = Target::PersonCard(Hit::Row(of));
        if look.hover.as_ref() == Some(&target) {
            s.rect(row, theme.ui.selected, 6.0);
        }
        let disc = Rect::new(row.x + 6.0, row.y + (ROW - AVATAR) / 2.0, AVATAR, AVATAR);
        s.rect(disc, theme.members[a.colour.min(theme.members.len() - 1)].colour, AVATAR / 2.0);
        let lw = fonts.measure(Face::UiSemibold, tiny, &a.initials);
        let letters = theme.initials(a.colour);
        push_text(
            s,
            fonts,
            (disc.x + (AVATAR - lw) / 2.0, disc),
            (Face::UiSemibold, tiny),
            letters,
            look.show(Theirs::initials(&a.initials)),
        );
        let name = if a.you { look.show(panes::you()) } else { look.show(presence::called(&a.name)) };
        let nx = disc.right() + 10.0;
        let fitted = fonts.fit_shown(Face::Ui, base, name.clone(), row.right() - 6.0 - nx);
        push_text(s, fonts, (nx, row), (Face::Ui, base), theme.ui.text, fitted);
        s.hit_area(row, target, name);
        y += ROW;
    }
    Some(y + PAD / 2.0)
}

/// One run of text at `x`, centred in `line`'s height.
fn push_text(
    s: &mut Scene,
    fonts: &Fonts,
    (x, line): (f32, Rect),
    (face, size): (Face, f32),
    colour: crate::model::theme::Rgba,
    text: Shown,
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
