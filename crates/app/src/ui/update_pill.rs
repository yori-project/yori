//! The sidebar's update pill, drawn: right of the
//! footer's gear, 20 px high and fully rounded, in the accent with the
//! text-on-accent colour (lifted under the pointer; the accent at half strength while it updates,
//! the needs-you red at 12% once this machine's update failed), its words
//! 11 px semibold; "1 not updated" beside it is a link in the accent. In
//! the rail, a 7 px accent dot at the gear's top right, ringed in the
//! window colour. What it says and what a click does is the model's
//! (`model::workspace::update_pill`); reopening is `reopen.rs`.

use super::App;
use super::scene::{Item, Look, Scene, Target, baseline, over};
use super::text::{Face, Fonts};
use crate::language::Said;
use crate::language::messages::machines;
use crate::model::layout::Rect;
use crate::model::workspace::{Pill, Pressed, Workspace};
use serde_json::{Value, json};

/// The pill's height, in a footer row of 28.
const HEIGHT: f32 = 20.0;
/// The space either side of its words.
const PAD: f32 = 9.0;
/// The gap between the gear, the pill and what follows it.
const GAP: f32 = 6.0;
/// The rail's dot.
const DOT: f32 = 7.0;

/// Where the pill was drawn, for `state`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawn {
    /// The pill in the footer, and its words as drawn.
    pub pill: Option<(Rect, String)>,
    /// The words beside it.
    pub beside: Option<Rect>,
    /// The rail's dot, by its centre.
    pub dot: Option<(f32, f32)>,
}

/// Draw the pill at the left of `span` (the footer between the gear and
/// "+ Add machine"), with the words beside it; where the footer's note
/// may start.
pub(super) fn footer_pill(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, span: Rect) -> f32 {
    let Some(pill) = w.update_pill() else { return span.x };
    let ui = &look.theme.ui;
    let size = look.ui_size * 11.0 / 13.0;
    // Cut only in a sidebar dragged very narrow.
    let words = fonts.fit_shown(Face::UiSemibold, size, look.show(pill.words()), (span.w - GAP - 2.0 * PAD).max(0.0));
    let width = fonts.measure(Face::UiSemibold, size, words.text()) + 2.0 * PAD;
    let r = Rect::new(span.x + GAP, span.y + (span.h - HEIGHT) / 2.0, width, HEIGHT);
    let hovered = look.hover == Some(Target::UpdatePill) && pill.clickable();
    let (fill, colour) = match &pill {
        Pill::Updating { .. } => (ui.accent.with_alpha(0.5), ui.text_on_accent),
        Pill::Failed => (ui.needs_you.with_alpha(if hovered { 0.2 } else { 0.12 }), ui.needs_you_text),
        _ if hovered => (over(ui.text.with_alpha(0.12), ui.accent), ui.text_on_accent),
        _ => (ui.accent, ui.text_on_accent),
    };
    s.rect(r, fill, HEIGHT / 2.0);
    let b = baseline(fonts, Face::UiSemibold, size, r.y, r.h);
    let (x, face) = (r.x + PAD, Face::UiSemibold);
    s.items.push(Item::Text { x, baseline: b, face, size, spacing: 0.0, colour, text: words.clone() });
    s.hit_area(r, Target::UpdatePill, look.show(pill.tooltip()));
    s.update_pill.pill = Some((r, words.text().to_string()));
    match pill.beside() {
        Some(beside) => {
            let x = r.right() + GAP;
            link_beside(s, look, fonts, beside, Rect::new(x, span.y, (span.right() - x).max(0.0), span.h))
        }
        None => r.right(),
    }
}

/// The words beside the pill, a link in the accent, at the left of
/// `room` and cut to fit it; where they end.
fn link_beside(s: &mut Scene, look: &Look, fonts: &mut Fonts, words: Said, room: Rect) -> f32 {
    let ui = &look.theme.ui;
    let size = look.ui_size * 11.0 / 13.0;
    let words = fonts.fit_shown(Face::Ui, size, look.show(words), room.w);
    let link = Rect::new(room.x, room.y, fonts.measure(Face::Ui, size, words.text()), room.h);
    let hovered = look.hover == Some(Target::NotUpdated);
    let colour = if hovered { over(ui.text.with_alpha(0.3), ui.accent) } else { ui.accent };
    let b = baseline(fonts, Face::Ui, size, link.y, link.h);
    s.items.push(Item::Text { x: link.x, baseline: b, face: Face::Ui, size, spacing: 0.0, colour, text: words });
    s.hit_area(link, Target::NotUpdated, look.show(machines::see_why()));
    s.update_pill.beside = Some(link);
    link.right()
}

/// The rail's dot on `gear`, while the pill shows: the gear itself
/// still opens the settings.
pub(super) fn rail_dot(s: &mut Scene, w: &Workspace, look: &Look, gear: Rect) {
    if w.update_pill().is_none() {
        return;
    }
    let ui = &look.theme.ui;
    let (cx, cy) = (gear.right() - 6.0, gear.y + 6.0);
    s.dot(cx, cy, DOT + 3.0, ui.window);
    s.dot(cx, cy, DOT, ui.accent);
    s.update_pill.dot = Some((cx, cy));
}

/// Add where the pill was drawn to `state`'s `update_pill`: `rect` and
/// `drawn` (its words as drawn), `beside_rect`, and `dot` (the rail's).
pub(super) fn add_drawn(state: &mut Value, drawn: &Drawn) {
    let rect = |r: &Rect| json!({"x": r.x, "y": r.y, "width": r.w, "height": r.h});
    let pill = &mut state["update_pill"];
    pill["rect"] = drawn.pill.as_ref().map(|(r, _)| rect(r)).unwrap_or(Value::Null);
    pill["drawn"] = json!(drawn.pill.as_ref().map(|(_, words)| words));
    pill["beside_rect"] = drawn.beside.as_ref().map(rect).unwrap_or(Value::Null);
    pill["dot"] = json!(drawn.dot.map(|(x, y)| json!({"x": x, "y": y})));
}

impl App {
    /// A click on the pill: the model's to do, but for "Reopen Yori",
    /// which quits once the click is done (saving the layout as any quit
    /// does), to be started again by `run`.
    pub(super) fn press_update_pill(&mut self) {
        if self.workspace.press_update_pill() == Pressed::Reopen && self.reopen.ask() {
            self.quit_asked = true;
        }
    }

    /// "Update all" has just ended with this machine updated: the app
    /// reopens by itself, as a click on "Reopen Yori" does.
    pub(super) fn reopen_once_updated(&mut self) {
        if self.workspace.take_reopen_due() && self.reopen.ask() {
            self.quit_asked = true;
        }
    }
}
