//! The sidebar's footer, in a rounded box: this machine's avatar (the
//! person's, once there are accounts), beside it what needs saying (the
//! update pill while it shows, what went wrong last, or that the daemon
//! isn't connected), else the app's version, and at the right "Add a machine" (its plus) and the settings gear.

use super::keep_end::fit_keeping_end;
use super::row_look;
use super::scene::{Look, Scene, Target, baseline, cog};
use super::sidebar::{plus, text, text_size};
use super::text::{Face, Fonts};
use super::{bar_row, canvas::Canvas};
use crate::language::messages::{commands, footer as messages};
use crate::language::{Message, Said, Shown, Theirs};
use crate::model::blocks::LayoutPiece as Piece;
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
const STATUS_WITH_SPACER: f32 = 130.;

/// Draw the footer in `area`: the sidebar's width inside its padding,
/// [`HEIGHT`] high.
pub(super) fn draw(mut c: Canvas, w: &Workspace, area: Rect, pieces: Option<&[Piece]>) {
    let Canvas { s, look, fonts } = &mut c;
    let ui = &look.theme.ui;
    s.boxed(area, ui.selected.with_alpha(0.4), ui.button_border, 1.0, row_look::RADIUS + 2.0);
    let row = area.inset(PADDING, PADDING, PADDING, PADDING);
    if let Some(pieces) = pieces {
        return ordered(&mut c, w, row, pieces);
    }
    let gear = Rect::new(row.right() - BUTTON, row.y + (row.h - BUTTON) / 2.0, BUTTON, BUTTON);
    settings(s, w, look, gear);
    let add = Rect::new(gear.x - 2.0 - BUTTON, gear.y, BUTTON, BUTTON);
    add_machine(s, look, add);
    let beside = Rect::new(row.x, row.y, (add.x - 6.0 - row.x).max(0.0), row.h);
    let line = avatar(s, w, look, fonts, beside);
    status(s, w, look, fonts, line);
}

fn ordered(c: &mut Canvas, w: &Workspace, row: Rect, pieces: &[Piece]) {
    for (piece, slot) in account_slots(row, pieces) {
        let at = Rect { y: slot.y + (slot.h - BUTTON) / 2., h: BUTTON, ..slot };
        match piece {
            Piece::Avatar => {
                avatar(c.s, w, c.look, c.fonts, slot);
            }
            Piece::Status => status(c.s, w, c.look, c.fonts, slot),
            Piece::Settings => settings(c.s, w, c.look, at),
            Piece::AddMachine => add_machine(c.s, c.look, at),
            _ => bar_row::draw(c, w, piece, slot, Target::ToggleSidebar),
        }
    }
}

fn account_slots(row: Rect, pieces: &[Piece]) -> Vec<(Piece, Rect)> {
    let fixed = |p| match p {
        Piece::Settings | Piece::AddMachine => BUTTON,
        Piece::Avatar => AVATAR,
        _ => bar_row::width(p),
    };
    let room = row.w - pieces.iter().map(|&p| bar_row::spaced(fixed(p))).sum::<f32>();
    let status_width = if pieces.contains(&Piece::Spacer) { room.min(STATUS_WITH_SPACER) } else { room };
    bar_row::slots(row, pieces, |p| match p {
        Piece::Status if status_width >= AVATAR => status_width,
        _ => fixed(p),
    })
}

fn settings(s: &mut Scene, w: &Workspace, look: &Look, gear: Rect) {
    let label = match w.keymap.label(Command::Settings) {
        Some(keys) => messages::settings(Theirs::keys(keys)),
        None => commands::settings(),
    };
    button(s, look, gear, Target::Settings, label);
    cog(s, gear.x + BUTTON / 2.0, gear.y + BUTTON / 2.0, 15.0, look.theme.ui.label);
}

fn add_machine(s: &mut Scene, look: &Look, add: Rect) {
    button(s, look, add, Target::AddMachine, commands::connect_machine());
    plus(s, add.x + BUTTON / 2.0, add.y + BUTTON / 2.0, 15.0, look.theme.ui.label);
}

/// A round icon button at `at`, filled while hovered.
fn button(s: &mut Scene, look: &Look, at: Rect, target: Target, label: Message) {
    if look.hover.as_ref() == Some(&target) {
        s.rect(at, look.theme.ui.selected, at.h / 2.0);
    }
    s.hit_area(at, target, look.languages.show(&label.into()));
}

/// This machine's avatar in the accent, its initials in it, at `row`'s
/// left; the room left beside it.
fn avatar(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, row: Rect) -> Rect {
    let x = row.x + AVATAR + 10.0;
    let room = (row.right() - x).max(0.0);
    let ui = &look.theme.ui;
    let small = status_size(look).round();
    let name = w.machines.get(w.machines.local_id()).map_or_else(|| "This machine".to_string(), |m| m.name.clone());
    let avatar = Rect::new(row.x, row.y + (row.h - AVATAR) / 2.0, AVATAR, AVATAR);
    s.rect(avatar, ui.accent, AVATAR / 2.0);
    let initials = presence::two_initials(&name);
    let iw = fonts.measure(Face::UiSemibold, small, &initials);
    let ib = baseline(fonts, Face::UiSemibold, small, avatar.y, avatar.h);
    text(
        s,
        (avatar.x + (AVATAR - iw) / 2.0).round(),
        ib,
        Face::UiSemibold,
        small,
        ui.text_on_accent,
        look.languages.show(&Theirs::initials(initials).into()),
    );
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
    let (said, colour) = match (w.footer(), &w.daemon) {
        (Some(note), _) => (note, ui.label),
        (None, Daemon::Connected) => return version(s, look, fonts, Rect::new(x, line.y, room, line.h)),
        (None, Daemon::Connecting) => (messages::connecting().into(), ui.label),
        (None, Daemon::Unavailable(_)) => (messages::unavailable().into(), ui.needs_you_text),
    };
    let mut text_room = room;
    if w.shows_setup_undo() {
        let undo_label = look.show(crate::language::messages::setup::undo());
        let uw = fonts.measure(Face::UiMedium, small, undo_label.text()) + 12.0;
        if text_room > uw + 24.0 {
            let ur = Rect::new(line.right() - uw, line.y + 1.0, uw, line.h - 2.0);
            let hit = Target::Setup(crate::model::setup::Hit::UndoAdded);
            let fill = if look.hover.as_ref() == Some(&hit) { ui.selected } else { ui.accent.with_alpha(0.28) };
            s.rect(ur, fill, 5.0);
            text(
                s,
                ur.x + 6.0,
                baseline(fonts, Face::UiMedium, small, ur.y, ur.h),
                Face::UiMedium,
                small,
                ui.text,
                undo_label.clone(),
            );
            s.hit_area(ur, hit, undo_label);
            text_room = (ur.x - 6.0 - x).max(0.0);
        }
    }
    let words =
        fitted(&mut Canvas { s, look, fonts }, &said, w.footer_short(), Rect::new(x, line.y, text_room, line.h));
    if w.footer().is_some() {
        s.footer = Some(words.text().to_string());
    }
    text(s, x, baseline(fonts, Face::Ui, small, line.y, line.h), Face::Ui, small, colour, words);
}

/// `said` in the status's size, or `short` or either cut where it doesn't fit
/// in `at`: then a tooltip there has it whole.
fn fitted(c: &mut Canvas, said: &Said, short: Option<&Said>, at: Rect) -> Shown {
    let look = c.look;
    let whole = look.languages.show(said);
    let short = short.map(|short| look.languages.show(short));
    let size = status_size(look);
    let fit = fit_keeping_end(c.fonts, (Face::Ui, size), whole.clone(), short, at.w);
    if fit != whole {
        c.s.hit_area(at, Target::FooterNote, whole);
    }
    fit
}

/// "Yori v0.4.24" in `line`: the name in the text's colour, the version
/// quieter.
fn version(s: &mut Scene, look: &Look, fonts: &mut Fonts, line: Rect) {
    let ui = &look.theme.ui;
    let size = text_size(look);
    let small = size * 11.0 / 13.0;
    let name = Theirs::app_name().into();
    let name_w = fonts.measure(Face::UiSemibold, size, look.languages.show(&name).text());
    text(
        s,
        line.x,
        baseline(fonts, Face::UiSemibold, size, line.y, line.h),
        Face::UiSemibold,
        size,
        ui.text,
        look.languages.show(&name),
    );
    let room = (line.w - name_w - 6.0).max(0.0);
    let release = Theirs::release(version_short(yori_version::Version::parse(app_version()).release));
    let x = line.x + name_w + 6.0;
    let words = fitted(&mut Canvas { s, look, fonts }, &release.into(), None, Rect::new(x, line.y, room, line.h));
    text(s, x, baseline(fonts, Face::Ui, size, line.y, line.h), Face::Ui, small, ui.label, words);
}

#[cfg(test)]
mod tests;
