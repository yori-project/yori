//! A machine's version line in the Machines section: the version it runs,
//! why it differs from the app's, and the offers to update it. Its own
//! module as the line this machine and every card draw alike.

use super::plan::said_line;
use super::{BUTTON, FIELD, LABEL, LINE, ROW, WIDE, button, field, text, wrap};
use crate::language::Languages;
use crate::model::layout::Rect;
use crate::model::machines::{FilesShown, MachineView};
use crate::model::theme::Rgba;
use crate::model::workspace::{CardField, CardState, Compared, Workspace, app_version, version_shown};
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// A card's version: what it runs, the lines under it,
/// and its update buttons or the version field.
pub(super) struct VersionPlan {
    /// `0.2.0 (a1b2c3d)`, or that it isn't known yet.
    value: String,
    /// The lines under it: how it compares, how the last update went, why
    /// it can't be updated from here.
    lines: Vec<(String, Rgba, bool)>,
    /// Its buttons, right to left: label, target, accessible name.
    offers: Vec<(&'static str, Target, String)>,
    /// The version field has the keyboard.
    typing: bool,
    /// The buttons go on the value's row (a wide card with nothing to say
    /// under it), as Copy beside the fingerprint.
    beside: bool,
    pub(super) height: f32,
}

/// The version field's widest.
const VERSION_FIELD: f32 = 220.0;

pub(super) fn version_plan(w: &Workspace, look: &Look, fonts: &mut Fonts, m: &MachineView, width: f32) -> VersionPlan {
    let small = look.ui_size * 12.0 / 13.0;
    let narrow = width < WIDE;
    let value_w = if narrow { width } else { width - LABEL };
    let card = w.machine_settings.cards.get(&m.id).cloned().unwrap_or_default();
    let value = m.build().map_or_else(|| "not known yet".to_string(), yori_client::Build::shown);
    let typing = w.machine_settings.typing.as_ref().is_some_and(|t| t.machine == m.id && t.field == CardField::Version);
    let lines: Vec<(String, Rgba, bool)> = under_version(w, look, m, &card, typing)
        .into_iter()
        .flat_map(|(t, c, dot)| {
            let room = if dot { value_w - 12.0 } else { value_w };
            let wrapped = wrap(fonts, Face::Ui, small, &t, room.max(0.0));
            wrapped.into_iter().enumerate().map(move |(i, l)| (l, c, dot && i == 0)).collect::<Vec<_>>()
        })
        .collect();
    let mut offers = Vec::new();
    if card.updating.is_none() && w.can_update(m).is_ok() && !typing {
        offers.push((
            "Update to a version…",
            Target::CardUpdate(m.id.clone()),
            format!("Update {} to a version", m.name),
        ));
        if w.offers_match(m) {
            offers.push((
                "Update to match this app",
                Target::CardMatch(m.id.clone()),
                format!("Update {} to match this app", m.name),
            ));
        }
    }
    let beside = !narrow && lines.is_empty() && !typing && !offers.is_empty();
    let mut height = if narrow { LINE + LINE } else { ROW };
    height += lines.len() as f32 * LINE;
    if typing {
        height += 4.0 + FIELD;
    } else if !offers.is_empty() && !beside {
        height += 6.0 + BUTTON;
    }
    height += 8.0;
    VersionPlan { value, lines, offers, typing, beside, height }
}

/// The lines under a card's version, before they are wrapped: how it
/// compares with this app, why it can't be updated from here, how the
/// last update went, the version field's hint, and the files its daemon
/// didn't read.
fn under_version(
    w: &Workspace,
    look: &Look,
    m: &MachineView,
    card: &CardState,
    typing: bool,
) -> Vec<(String, Rgba, bool)> {
    let ui = &look.theme.ui;
    let mut lines = Vec::new();
    let app = version_shown(app_version());
    match w.compared(m) {
        Compared::Behind => lines.push((format!("Behind this app's {app}."), ui.needs_you_text, false)),
        Compared::Different => lines.push((format!("Not this app's {app}."), ui.accent, false)),
        Compared::Same | Compared::Unknown => {}
    }
    if let Err(why) = w.can_update(m)
        && card.update.is_none()
    {
        lines.push((format!("{}.", capital(&Languages::english(&why))), ui.label, false));
    }
    lines.extend(said_line(&card.update, look));
    if typing {
        lines.push(("A version, like 0.2.0, or nothing for the latest. Enter updates.".into(), ui.label, false));
    }
    lines.extend(files_lines(m, look));
    lines
}

/// The files `m`'s daemon didn't read, one line each: as it says them
/// now, or, while it isn't reached, dimmed under a line saying they are
/// as last seen.
fn files_lines(m: &MachineView, look: &Look) -> Vec<(String, Rgba, bool)> {
    let ui = &look.theme.ui;
    match m.files_shown() {
        None => Vec::new(),
        Some(FilesShown::Now(lines)) => lines.into_iter().map(|l| (l, ui.secondary, false)).collect(),
        Some(FilesShown::AsLastSeen(lines)) => {
            let heading = m.files_as_last_seen(std::time::SystemTime::now());
            std::iter::once(heading).chain(lines).map(|l| (l, ui.label, false)).collect()
        }
    }
}

/// `t` with its first letter a capital.
fn capital(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Draw `v` for `m` from `y` between `left` and `right`: its new `y`.
#[allow(clippy::too_many_arguments)] // where, what, and how it looks
pub(super) fn draw_version(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    v: &VersionPlan,
    m: &MachineView,
    left: f32,
    right: f32,
    y: f32,
) -> f32 {
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.0 / 13.0;
    let narrow = right - left < WIDE;
    let value_x = if narrow { left } else { left + LABEL };
    let mut y = y;
    text(s, fonts, Face::Ui, small, left, y, if narrow { LINE } else { ROW }, ui.label, "Yori".into());
    if narrow {
        y += LINE;
    }
    let h = if narrow { LINE } else { ROW };
    let colour = if m.build().is_some() { ui.text } else { ui.label };
    let mut value_right = right;
    if v.beside {
        for (label, target, name) in &v.offers {
            let b = button(s, look, fonts, value_right, y + 1.0, label, target.clone(), name.clone(), false);
            value_right = b.x - 8.0;
        }
    }
    let value = fonts.fit(Face::Ui, small, &v.value, (value_right - value_x).max(0.0));
    text(s, fonts, Face::Ui, small, value_x, y, h, colour, value);
    y += h;
    for (line, colour, dot) in &v.lines {
        let mut lx = value_x;
        if *dot {
            s.dot(lx + 3.0, y + LINE / 2.0, 6.0, *colour);
            lx += 12.0;
        }
        let fitted = fonts.fit(Face::Ui, small, line, (right - lx).max(0.0));
        text(s, fonts, Face::Ui, small, lx, y, LINE, *colour, fitted);
        y += LINE;
    }
    if v.typing {
        y += 4.0;
        let shown = w.machine_settings.typing.as_ref().map(|t| t.text.clone()).unwrap_or_default();
        let r = Rect::new(value_x, y, (right - value_x).clamp(0.0, VERSION_FIELD), FIELD);
        let target = Target::CardField(m.id.clone(), CardField::Version);
        field(s, look, fonts, r, Face::Mono, &shown, "the latest", true, target, format!("Version for {}", m.name));
        y += FIELD;
    } else if !v.offers.is_empty() && !v.beside {
        y += 6.0;
        let mut end = right;
        for (label, target, name) in &v.offers {
            let b = button(s, look, fonts, end, y, label, target.clone(), name.clone(), false);
            end = b.x - 8.0;
        }
        y += BUTTON;
    }
    y + 8.0
}
