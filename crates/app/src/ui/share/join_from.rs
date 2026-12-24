//! "They join from" (the ShareAnywhere board): its label,
//! the two places as segments on a track, as "They can" is, and the line
//! under them saying what the chosen place means.

use super::hit::Hit;
use super::{pieces, text, wrap_shown};
use crate::language::Said;
use crate::language::messages::sharing;
use crate::model::layout::Rect;
use crate::model::share::join_from::{PLACES, place_words};
use crate::ui::menu_look;
use crate::ui::scene::{Look, Scene};
use crate::ui::text::{Face, Fonts};
use yori_client::JoinFrom;

/// The line's indent under the track (the board's 4 px).
const LINE_INDENT: f32 = 4.0;

/// What the choice shows.
pub(super) struct JoinFromChoice<'a> {
    /// The dialog's machine's name.
    pub machine: &'a str,
    /// The place chosen.
    pub from: JoinFrom,
    /// The line under it.
    pub line: Option<Said>,
    /// Whether its segments take a click.
    pub enabled: bool,
}

/// Draw `choice` from `at`'s top left, within its width: its height.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: Rect, choice: &JoinFromChoice) -> f32 {
    let small = look.ui_size * 12.0 / 13.0;
    let small_h = (small * 1.5).round();
    menu_look::label(s, look, fonts, Rect::new(at.x, at.y, 0.0, small_h), look.show(sharing::join_from()));
    let options = PLACES.map(|from| pieces::Segment {
        shown: place_words(from, choice.machine),
        name: place_words(from, choice.machine),
        hit: Hit::From(from),
        chosen: choice.from == from,
    });
    let track = Rect::new(at.x, at.y + small_h + 6.0, at.w, 0.0);
    let mut y = track.y + pieces::segments(s, look, fonts, track, &pieces::Choice { options, enabled: choice.enabled });
    y += 8.0;
    let line = choice.line.clone().map(|line| look.show(line));
    let lines = line.map(|line| wrap_shown(fonts, Face::Ui, small, &line, at.w - 2.0 * LINE_INDENT));
    for l in lines.unwrap_or_default() {
        text(s, fonts, Face::Ui, small, at.x + LINE_INDENT, y, small_h, look.theme.ui.muted, l);
        y += small_h;
    }
    y - at.y
}
