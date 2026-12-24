//! A machine's version line in the Machines section: the version it runs,
//! why it differs from the app's, and the offers to update it. Its own
//! module as the line this machine and every card draw alike.

use super::plan::{Line, said_line, wrapped};
use super::{BUTTON, FIELD, LABEL, LINE, ROW, WIDE, button, field, text};
use crate::language::messages::machines;
use crate::language::{Said, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::machines::{FilesShown, MachineView};
use crate::model::workspace::{CardField, CardState, Compared, Workspace, app_version, version_shown};
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// A card's version: what it runs, the lines under it,
/// and its update buttons or the version field.
pub(super) struct VersionPlan {
    /// `0.2.0 (a1b2c3d)`, or that it isn't known yet.
    value: Shown,
    /// The lines under it: how it compares, how the last update went, why
    /// it can't be updated from here.
    lines: Vec<Line>,
    /// Its buttons, right to left: label, target, accessible name.
    offers: Vec<(Shown, Target, Shown)>,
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
    let value = match m.build() {
        Some(build) => look.show(Theirs::release(build.shown())),
        None => look.show(machines::version_unknown()),
    };
    let typing = w.machine_settings.typing.as_ref().is_some_and(|t| t.machine == m.id && t.field == CardField::Version);
    let lines = wrapped(fonts, small, under_version(w, look, m, &card, typing), value_w);
    let mut offers = Vec::new();
    if card.updating.is_none() && w.can_update(m).is_ok() && !typing {
        offers.push((
            look.show(machines::update_to_version()),
            Target::CardUpdate(m.id.clone()),
            look.show(machines::update_machine_to(Theirs::name(&m.name))),
        ));
        if w.offers_match(m) {
            offers.push((
                look.show(machines::match_app()),
                Target::CardMatch(m.id.clone()),
                look.show(machines::update_to_match(Theirs::name(&m.name))),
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
fn under_version(w: &Workspace, look: &Look, m: &MachineView, card: &CardState, typing: bool) -> Vec<Line> {
    let ui = &look.theme.ui;
    let mut lines = Vec::new();
    let app = || Theirs::release(version_shown(app_version()));
    match w.compared(m) {
        Compared::Behind => lines.push((look.show(machines::behind(app())), ui.needs_you_text, false)),
        Compared::Different => lines.push((look.show(machines::differs(app())), ui.accent, false)),
        Compared::Same | Compared::Unknown => {}
    }
    if let Err(why) = w.can_update(m)
        && card.update.is_none()
    {
        lines.push((look.show(why).capitalised(), ui.label, false));
    }
    lines.extend(said_line(&card.update, look));
    if typing {
        lines.push((look.show(machines::version_hint()), ui.label, false));
    }
    lines.extend(files_lines(m, look));
    lines
}

/// The files `m`'s daemon didn't read, one line each: as it says them
/// now, or, while it isn't reached, dimmed under a line saying they are
/// as last seen.
fn files_lines(m: &MachineView, look: &Look) -> Vec<Line> {
    let ui = &look.theme.ui;
    match m.files_shown() {
        None => Vec::new(),
        Some(FilesShown::Now(lines)) => {
            lines.into_iter().map(|l| (look.show(Said::AsSent(l)), ui.secondary, false)).collect()
        }
        Some(FilesShown::AsLastSeen(lines)) => {
            let heading = m.files_as_last_seen(std::time::SystemTime::now());
            std::iter::once(heading)
                .chain(lines.into_iter().map(Said::AsSent))
                .map(|l| (look.show(l), ui.label, false))
                .collect()
        }
    }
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
    text(s, fonts, Face::Ui, small, left, y, if narrow { LINE } else { ROW }, ui.label, look.show(Theirs::app_name()));
    if narrow {
        y += LINE;
    }
    let h = if narrow { LINE } else { ROW };
    let colour = if m.build().is_some() { ui.text } else { ui.label };
    let mut value_right = right;
    if v.beside {
        for (label, target, name) in &v.offers {
            let b = button(s, look, fonts, value_right, y + 1.0, label.clone(), target.clone(), name.clone(), false);
            value_right = b.x - 8.0;
        }
    }
    let value = fonts.fit_shown(Face::Ui, small, v.value.clone(), (value_right - value_x).max(0.0));
    text(s, fonts, Face::Ui, small, value_x, y, h, colour, value);
    y += h;
    for (line, colour, dot) in &v.lines {
        let mut lx = value_x;
        if *dot {
            s.dot(lx + 3.0, y + LINE / 2.0, 6.0, *colour);
            lx += 12.0;
        }
        let fitted = fonts.fit_shown(Face::Ui, small, line.clone(), (right - lx).max(0.0));
        text(s, fonts, Face::Ui, small, lx, y, LINE, *colour, fitted);
        y += LINE;
    }
    if v.typing {
        y += 4.0;
        version_field(s, w, look, fonts, Rect::new(value_x, y, (right - value_x).clamp(0.0, VERSION_FIELD), FIELD), m);
        y += FIELD;
    } else if !v.offers.is_empty() && !v.beside {
        y += 6.0;
        let mut end = right;
        for (label, target, name) in &v.offers {
            let b = button(s, look, fonts, end, y, label.clone(), target.clone(), name.clone(), false);
            end = b.x - 8.0;
        }
        y += BUTTON;
    }
    y + 8.0
}

/// The field a version to update `m` to is typed in.
fn version_field(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, rect: Rect, m: &MachineView) {
    let typed = w.machine_settings.typing.as_ref().map(|t| t.text.clone()).unwrap_or_default();
    let target = Target::CardField(m.id.clone(), CardField::Version);
    let hint = look.show(machines::the_latest_release());
    let name = look.show(machines::version_for(Theirs::name(&m.name)));
    field(s, look, fonts, rect, Face::Mono, &typed, hint, true, target, name);
}
