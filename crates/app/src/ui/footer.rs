//! The sidebar's footer, in a rounded box: this machine's avatar (the
//! person's, once there are accounts), beside it what needs saying (the
//! update pill while it shows, what went wrong last, or that the daemon
//! isn't connected), else the app's version, and at the right Extensions
//! when enabled, "Add a machine" (its plus) and the settings gear.

use super::row_look;
use super::scene::{Look, Scene, Target, baseline, cog};
use super::sidebar::{plus, text, text_size};
use super::text::{Face, Fonts};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::machines::version_short;
use crate::model::presence;
use crate::model::sidebar::FOOTER_BOX;
use crate::model::workspace::{Daemon, Workspace, app_version};

/// The footer's height: its box.
pub(super) const HEIGHT: f32 = FOOTER_BOX;
/// Between the box's edge and the row inside it.
const PADDING: f32 = row_look::INSET;
/// The avatar, and each button at the right.
const AVATAR: f32 = 32.0;
const BUTTON: f32 = 30.0;
/// The status's line beside the avatar.
const LINE: f32 = 20.0;

/// Draw the footer in `area`: the sidebar's width inside its padding,
/// [`HEIGHT`] high.
pub(super) fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, area: Rect) {
    let ui = &look.theme.ui;
    s.boxed(area, ui.selected.with_alpha(0.4), ui.button_border, 1.0, row_look::RADIUS + 2.0);
    let row = area.inset(PADDING, PADDING, PADDING, PADDING);
    let gear = Rect::new(row.right() - BUTTON, row.y + (row.h - BUTTON) / 2.0, BUTTON, BUTTON);
    let settings_label = w.keymap.label(Command::Settings).unwrap_or_default();
    button(s, look, gear, Target::Settings, format!("Settings {settings_label}"));
    cog(s, gear.x + BUTTON / 2.0, gear.y + BUTTON / 2.0, 15.0, ui.label);
    let add = Rect::new(gear.x - 2.0 - BUTTON, gear.y, BUTTON, BUTTON);
    button(s, look, add, Target::AddMachine, "Add a machine".into());
    plus(s, add.x + BUTTON / 2.0, add.y + BUTTON / 2.0, 15.0, ui.label);
    let left = if crate::panel::SUPPORTED {
        let rect = Rect::new(add.x - BUTTON - 2., gear.y, BUTTON, BUTTON);
        button(s, look, rect, Target::Extensions, "Extensions".into());
        for (dx, dy) in [(7., 7.), (16., 7.), (7., 16.), (16., 16.)] {
            s.rect(Rect::new(rect.x + dx, rect.y + dy, 7., 7.), ui.label, 2.);
        }
        rect.x
    } else {
        add.x
    };
    let beside = Rect::new(row.x, row.y, (left - 6.0 - row.x).max(0.0), row.h);
    let line = avatar(s, w, look, fonts, beside);
    status(s, w, look, fonts, line);
}

/// A round icon button at `at`, filled while hovered.
fn button(s: &mut Scene, look: &Look, at: Rect, target: Target, label: String) {
    if look.hover.as_ref() == Some(&target) {
        s.rect(at, look.theme.ui.selected, at.h / 2.0);
    }
    s.hit_area(at, target, label);
}

/// This machine's avatar in the accent, its initials in it, at `row`'s
/// left; the room left beside it.
fn avatar(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, row: Rect) -> Rect {
    let x = row.x + AVATAR + 10.0;
    let room = (row.right() - x).max(0.0);
    // The extra Extensions button must not crowd out a compact refusal.
    if crate::panel::SUPPORTED
        && let Some(short) = w.footer_short()
        && (w.update_pill().is_some() || fonts.measure(Face::Ui, status_size(look), short) > room)
    {
        return row;
    }
    let ui = &look.theme.ui;
    let small = status_size(look).round();
    let name = w.machines.get(w.machines.local_id()).map_or_else(|| "This machine".to_string(), |m| m.name.clone());
    let avatar = Rect::new(row.x, row.y + (row.h - AVATAR) / 2.0, AVATAR, AVATAR);
    s.rect(avatar, ui.accent, AVATAR / 2.0);
    let initials = presence::two_initials(&name);
    let iw = fonts.measure(Face::UiSemibold, small, &initials);
    let ib = baseline(fonts, Face::UiSemibold, small, avatar.y, avatar.h);
    text(s, (avatar.x + (AVATAR - iw) / 2.0).round(), ib, Face::UiSemibold, small, ui.text_on_accent, initials);
    Rect::new(x, row.y, room, row.h)
}

fn status_size(look: &Look) -> f32 {
    text_size(look) * 11.0 / 13.0
}

/// Beside the avatar, centred in `beside`: the update pill while it shows,
/// then the last refusal or what's wrong in the person's files
/// (`Workspace::footer`), then the daemon's state unless it is connected,
/// else the app's version.
fn status(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, beside: Rect) {
    let ui = &look.theme.ui;
    let small = status_size(look);
    let line = Rect::new(beside.x, beside.y + (beside.h - LINE) / 2.0, beside.w, LINE);
    let pill_end = super::update_pill::footer_pill(s, w, look, fonts, line);
    let x = if w.update_pill().is_some() { pill_end + 6.0 } else { line.x };
    let room = (line.right() - x).max(0.0);
    let (words, colour) = match (w.footer(), &w.daemon) {
        (Some(note), _) => {
            let fitted = super::panebar::fit_keeping_action(fonts, Face::Ui, small, &note, w.footer_short(), room);
            s.footer = Some(fitted.clone());
            (fitted, ui.label)
        }
        (None, Daemon::Connected) => return version(s, look, fonts, Rect::new(x, line.y, room, line.h)),
        (None, Daemon::Connecting) => (fonts.fit(Face::Ui, small, "connecting to the daemon…", room), ui.label),
        (None, Daemon::Unavailable(_)) => (fonts.fit(Face::Ui, small, "daemon unavailable", room), ui.needs_you_text),
    };
    text(s, x, baseline(fonts, Face::Ui, small, line.y, line.h), Face::Ui, small, colour, words);
}

/// "Yori v0.4.24" in `line`: the name in the text's colour, the version
/// quieter.
fn version(s: &mut Scene, look: &Look, fonts: &mut Fonts, line: Rect) {
    let ui = &look.theme.ui;
    let size = text_size(look);
    let small = size * 11.0 / 13.0;
    let name_w = fonts.measure(Face::UiSemibold, size, "Yori");
    text(
        s,
        line.x,
        baseline(fonts, Face::UiSemibold, size, line.y, line.h),
        Face::UiSemibold,
        size,
        ui.text,
        "Yori".into(),
    );
    let room = (line.w - name_w - 6.0).max(0.0);
    let words = fonts.fit(Face::Ui, small, &version_short(yori_version::Version::parse(app_version()).release), room);
    let x = line.x + name_w + 6.0;
    text(s, x, baseline(fonts, Face::Ui, size, line.y, line.h), Face::Ui, small, ui.label, words);
}
