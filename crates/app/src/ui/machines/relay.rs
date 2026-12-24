//! A card's path line and its "Reach from anywhere" (the
//! `RelayToggle` board): under the name, the path's mark and words while
//! the machine answers; before the foot, a section of its own with the
//! title, the words under it, the switch at the right and what the last
//! change came to; a machine only its relay reaches ringed in amber.

use super::{LINE, text, wrap_shown};
use crate::language::messages::machines;
use crate::language::{Message, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::machine_path::Mark;
use crate::model::machines::{MachineId, MachineView, Reach};
use crate::model::no_relay::no_relay;
use crate::model::theme::Rgba;
use crate::model::workspace::{CardState, RelayNote, RelayRow, relay_row};
use crate::ui::path_mark::{centred, path_mark};
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// The switch's size (the board's 42 × 24), its knob's and its inset.
const SWITCH: (f32, f32) = (42.0, 24.0);
const KNOB: f32 = 18.0;
const KNOB_INSET: f32 = 3.0;
/// The title's line, and a line of the words under it.
const TITLE: f32 = 20.0;
const WORDS: f32 = 17.0;
/// Above the section's rule, and between it and the title.
const ABOVE: f32 = 10.0;

/// The card's relay section, measured: its words' lines and its note's.
pub(super) struct RelayPlan {
    machine: MachineId,
    row: RelayRow,
    help: Vec<Shown>,
    note: Vec<Shown>,
    note_colour: NoteColour,
    pub(super) height: f32,
}

/// What a note is said in.
#[derive(Clone, Copy)]
enum NoteColour {
    Quiet,
    Refused,
}

/// The path line's height: a line while the machine answers.
pub(super) fn path_line(m: &MachineView) -> f32 {
    if matches!(m.shown_reach(), Reach::Online { .. }) { LINE } else { 0.0 }
}

/// Draw the path line with its top-left at `at`, if the machine answers:
/// where the next line goes.
pub(super) fn draw_path_line(s: &mut Scene, look: &Look, fonts: &mut Fonts, m: &MachineView, at: [f32; 2]) -> f32 {
    let [x, y] = at;
    let Reach::Online { path, .. } = m.shown_reach() else { return y };
    let place = centred(x, y + LINE / 2.0, 20.0);
    path_mark(s, look, Mark::of(&path), place);
    let words = m.words(std::time::SystemTime::now());
    text(s, fonts, Face::Ui, look.ui_size, x + place.w + 8.0, y, LINE, look.theme.ui.secondary, look.show(words));
    y + LINE
}

/// Measure `m`'s relay section across `inner`.
pub(super) fn plan(look: &Look, fonts: &mut Fonts, m: &MachineView, card: &CardState, inner: f32) -> RelayPlan {
    let size = look.ui_size * 12.5 / 13.0;
    let row = relay_row(m);
    let words_w = (inner - SWITCH.0 - 16.0).max(0.0);
    let help = wrap_shown(fonts, Face::Ui, size, &look.show(row.help.clone()), words_w);
    let (note, note_colour) = match &card.relay {
        Some(RelayNote::Asking) => (vec![look.show(machines::asking(Theirs::name(&m.name)))], NoteColour::Quiet),
        Some(RelayNote::Said(said)) => {
            let colour = if said.refused { NoteColour::Refused } else { NoteColour::Quiet };
            (wrap_shown(fonts, Face::Ui, size, &look.show(said.text.clone()), inner), colour)
        }
        None => (Vec::new(), NoteColour::Quiet),
    };
    let body = (TITLE + 3.0 + help.len() as f32 * WORDS).max(SWITCH.1 + 2.0);
    let note_h = if note.is_empty() { 0.0 } else { 10.0 + note.len() as f32 * WORDS };
    let height = ABOVE + 1.0 + ABOVE + body + note_h;
    RelayPlan { machine: m.id.clone(), row, help, note, note_colour, height }
}

/// Where a card's relay section goes: across `span` (its left and
/// right), from `top`, in the card at `card`.
pub(super) struct Place {
    pub(super) span: (f32, f32),
    pub(super) card: Rect,
    pub(super) top: f32,
}

/// Draw the section planned in `p` at `place`: where it ends.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, p: &RelayPlan, place: Place) -> f32 {
    let Place { span: (left, right), card, top: y } = place;
    let ui = &look.theme.ui;
    if p.row.warns {
        s.boxed(card, Rgba::default(), ui.warning.with_alpha(0.45), 1.0, 14.0);
    }
    let mut y = y + ABOVE;
    s.rect(Rect::new(left, y, right - left, 1.0), ui.divider, 0.0);
    y += 1.0 + ABOVE;
    let title = look.ui_size * 14.0 / 13.0;
    text(s, fonts, Face::UiSemibold, title, left, y, TITLE, ui.text, look.show(machines::reach_from_anywhere()));
    if let Some(switch) = &p.row.switch {
        let at = Rect::new(right - SWITCH.0, y + 2.0, SWITCH.0, SWITCH.1);
        draw_switch(s, look, at, switch.on, switch.enabled);
        if switch.enabled {
            s.hit_area(at, Target::CardRelay(p.machine.clone()), look.show(switch.label.clone()));
        }
    }
    let size = look.ui_size * 12.5 / 13.0;
    let help_colour = if p.row.warns { ui.secondary } else { ui.label };
    let mut ly = y + TITLE + 3.0;
    for line in &p.help {
        text(s, fonts, Face::Ui, size, left, ly, WORDS, help_colour, line.clone());
        ly += WORDS;
    }
    let mut y = (y + (TITLE + 3.0 + p.help.len() as f32 * WORDS).max(SWITCH.1 + 2.0)).max(ly);
    if !p.note.is_empty() {
        y += 10.0;
        let colour = match p.note_colour {
            NoteColour::Quiet => ui.secondary,
            NoteColour::Refused => ui.needs_you_text,
        };
        for line in &p.note {
            text(s, fonts, Face::Ui, size, left, y, WORDS, colour, line.clone());
            y += WORDS;
        }
    }
    y
}

/// The switch: its track in the accent when on, its knob at that side;
/// dimmer when it can't be used.
fn draw_switch(s: &mut Scene, look: &Look, at: Rect, on: bool, enabled: bool) {
    let ui = &look.theme.ui;
    let (track, knob) = match (on, enabled) {
        (true, _) => (ui.accent, ui.text_on_accent),
        (false, true) => (ui.selected, ui.label),
        (false, false) => (ui.selected.with_alpha(0.6), ui.label.with_alpha(0.5)),
    };
    s.rect(at, track, at.h / 2.0);
    let kx = if on { at.right() - KNOB_INSET - KNOB } else { at.x + KNOB_INSET };
    s.rect(Rect::new(kx, at.y + KNOB_INSET, KNOB, KNOB), knob, KNOB / 2.0);
}

/// The line before the cards, once there are any: this machine's own
/// relay, as its daemon told it, or that it uses none.
pub(super) fn intro(w: &crate::model::workspace::Workspace, plans: &[super::plan::Plan]) -> Option<Message> {
    if plans.is_empty() {
        return None;
    }
    Some(match w.machines.this_relay.as_ref()? {
        Ok(relay) => machines::reached_through(
            Theirs::address(relay),
            Theirs::code("network.relay"),
            Theirs::path("config.toml"),
        ),
        Err(why) => no_relay(machines::this(), *why),
    })
}
