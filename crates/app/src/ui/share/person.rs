//! A person's row in People with access: their avatar, name and line,
//! and the controls for them. Its own module as the
//! row measured and drawn once per person.

use super::button::{Style, button};
use super::hit::Hit;
use super::wrap::wrap;
use super::{AVATAR, BUTTON, pieces, text};
use crate::model::layout::Rect;
use crate::model::share::{self, Kind, Share};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};
use yori_client::Role;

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
        p.initials.clone(),
    );
}

/// How tall a person's row is: 48 px, more while it asks first.
pub(super) fn row_height(
    fonts: &mut Fonts,
    look: &Look,
    p: &share::Person,
    removing: Option<String>,
    inner: f32,
) -> f32 {
    let base = look.ui_size;
    let line_h = (base * 1.5).round();
    let small = base * 12.0 / 13.0;
    let small_h = (small * 1.5).round();
    let text_w = (inner - AVATAR - 12.0 - controls_width(fonts, look, p)).max(80.0);
    let name = wrap(fonts, Face::Ui, base, &p.name, text_w).len() as f32 * line_h;
    let sub = wrap(fonts, Face::Ui, small, &p.sub, text_w).len() as f32 * small_h;
    let mut h = (name + sub + 16.0).max(48.0);
    if let Some(t) = removing {
        h += wrap(fonts, Face::Ui, base, &t, inner - AVATAR - 12.0).len() as f32 * line_h + 8.0 + BUTTON + 10.0;
    }
    h
}

/// The width a row's controls take at its right.
fn controls_width(fonts: &mut Fonts, look: &Look, p: &share::Person) -> f32 {
    let base = look.ui_size;
    match p.kind {
        Kind::You | Kind::Owner => fonts.measure(Face::Ui, base, "Owner") + 12.0,
        Kind::Member => {
            fonts.measure(Face::UiMedium, base, "Can drive")
                + fonts.measure(Face::UiMedium, base, "Watch only")
                + 24.0
                + fonts.measure(Face::UiMedium, base, "Remove")
                + 20.0
                + 20.0
        }
        Kind::Invite => fonts.measure(Face::UiMedium, base, "Revoke") + 32.0,
    }
}

/// One person's row: their avatar, name and what they do, and at the
/// right "Owner", their role choice and "Remove", or "Revoke"; while it
/// asks first, what removing them ends and "Remove …" / "Keep".
#[allow(clippy::too_many_arguments)] // a row: where, whom, and what it asks
pub(super) fn row(
    s: &mut Scene,
    w: &Workspace,
    share: &Share,
    look: &Look,
    fonts: &mut Fonts,
    p: &share::Person,
    removing: Option<String>,
    r: Rect,
) {
    let _ = w;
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
    for l in wrap(fonts, Face::Ui, base, &p.name, text_w) {
        text(s, fonts, Face::Ui, base, tx, y, line_h, ui.text, l);
        y += line_h;
    }
    for l in wrap(fonts, Face::Ui, small, &p.sub, text_w) {
        text(s, fonts, Face::Ui, small, tx, y, small_h, ui.muted, l);
        y += small_h;
    }
    let right = r.right();
    let by = r.y + 8.0;
    let busy = p.key.is_some_and(|k| share.busy.contains(&k));
    match p.kind {
        Kind::You | Kind::Owner => {
            let ow = fonts.measure(Face::Ui, base, "Owner");
            text(s, fonts, Face::Ui, base, right - ow, by, BUTTON, ui.muted, "Owner".into());
        }
        Kind::Invite => {
            if let Some(id) = p.invite {
                button(
                    s,
                    look,
                    fonts,
                    right,
                    by,
                    "Revoke",
                    Hit::Revoke(id),
                    format!("Revoke key code {id}"),
                    Style::Danger,
                );
            }
        }
        Kind::Member => {
            let Some(key) = p.key else { return };
            if removing.is_none() {
                let style = if busy { Style::Waiting } else { Style::Danger };
                let rm =
                    button(s, look, fonts, right, by, "Remove", Hit::Remove(key), format!("Remove {}", p.name), style);
                // The role choice: two halves, the chosen one filled (the
                // board's "Can drive" / "Watch only").
                let (mut cr, under) = (rm.x - 12.0, s.items.len());
                for (role, words) in [(Role::Viewer, "Watch only"), (Role::Editor, "Can drive")] {
                    let chosen = p.role == role;
                    let ww = fonts.measure(Face::UiMedium, base, words) + 20.0;
                    let rr = Rect::new(cr - ww, by, ww, BUTTON);
                    let target = Target::Share(Hit::MemberRole(key, role));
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
                    text(s, fonts, Face::UiMedium, base, rr.x + 10.0, rr.y, rr.h, colour, words.into());
                    if !busy && !chosen {
                        s.hit_area(rr, target, format!("Role of {}: {words}", p.name));
                    }
                    cr = rr.x - 4.0;
                }
                pieces::track(s, ui, under, Rect::new(cr + 1.0, by - 3.0, rm.x - 12.0 - cr + 2.0, BUTTON + 6.0));
            }
            if let Some(t) = removing {
                let mut y = r.y + 8.0 + (line_h + small_h).max(32.0) + 6.0;
                for l in wrap(fonts, Face::Ui, base, &t, r.w - AVATAR - 12.0) {
                    text(s, fonts, Face::Ui, base, tx, y, line_h, ui.needs_you_text, l);
                    y += line_h;
                }
                y += 8.0;
                let label = format!("Remove {} from {}", p.name, share.session_name);
                let rm = button(s, look, fonts, right, y, &label, Hit::ConfirmRemove, label.clone(), Style::Danger);
                button(s, look, fonts, rm.x - 8.0, y, "Keep", Hit::Keep, format!("Keep {}", p.name), Style::Plain);
            }
        }
    }
}
