//! The form of one entry: its name and look, what it does, and where it shows.
//! It is written as it changes, but for a new action, which is created.

use super::super::Hit;
use super::super::controls::{Button, Choice, Kind, Shades, Track, buttons, chips, segments, set, text};
use super::super::field::{self, Field};
use super::icons;
use crate::language::messages::snippets as says;
use crate::language::{Said, Shown};
use crate::model::layout::Rect;
use crate::model::quick_actions::{ActionKind, InPane, Lifted, Machines, Placed, QuickActionDraft, RowAt, Surface};
use crate::model::theme::Rgba;
use crate::model::workspace::quick_actions::KeysIn;
use crate::model::workspace::{DropdownRow, Workspace};
use crate::ui::canvas::Canvas;
use crate::ui::form::controls::{self as rows, CONTROL, Dropdown, Place, Shows};
use crate::ui::quick_actions::draw_action_look;
use crate::ui::text::Face;

/// Between two parts of the form.
const GAP: f32 = 18.0;
/// Between choices and what is said of them.
const UNDER: f32 = 7.0;

/// Draw the form of `draft` in `at`, from its top: where it ends.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    let mut y = identity(c, w, draft, at) + GAP;
    if !draft.does.is_group() {
        y = does(c, w, Rect { y, ..at }) + GAP;
        y = runs_in(c, draft, Rect { y, ..at });
    }
    y = icons::draw(c, w, draft, Rect { y, ..at });
    y = where_shown(c, w, draft, Rect { y, ..at });
    y = only_on(c, w, draft, Rect { y, ..at }) + GAP;
    foot(c, w, draft, Rect { y, ..at })
}

/// A small heading over a part: where that starts.
pub(super) fn caption(c: &mut Canvas, at: Rect, words: &str) -> f32 {
    let set = set(c, Face::UiMedium, 12.0, c.ui().label);
    text(c, Rect { h: 18.0, ..at }, set, words);
    at.y + 24.0
}

/// `words` in quiet lines: where they end.
pub(super) fn note(c: &mut Canvas, at: Rect, words: &str, colour: Rgba) -> f32 {
    let set = set(c, Face::Ui, 12.0, colour);
    let shown: Shown = c.look.show(Said::AsSent(words.into()));
    let mut y = at.y;
    for line in c.wrap(set, &shown, at.w) {
        c.text(Rect { y, h: 17.0, ..at }, set, line);
        y += 17.0;
    }
    y
}

fn identity(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    if let Some(look) = w.quick_look(&draft.does) {
        draw_action_look(c, &look, Rect::new(at.x, at.y + 1.0, 34.0, 34.0), false);
    }
    let field = Field {
        input: &draft.label,
        placeholder: if draft.does.is_group() { "Group name (optional)" } else { &draft.own_name },
        label: "Name",
        hit: Hit::NameField,
        focused: w.quick_actions_shown() && w.quick_actions.keys == KeysIn::Name,
        face: Face::UiSemibold,
        before: 0.0,
    };
    field.draw(c, Rect::new(at.x + 44.0, at.y + 1.0, at.w - 44.0, field::HEIGHT));
    let y = at.y + field::HEIGHT + 2.0;
    match &draft.error {
        Some(why) => note(c, Rect { y: y + 7.0, ..at }, why, c.ui().needs_you_text),
        None => y,
    }
}

/// The surfaces to pick from, and under them what is said of those picked, so
/// picking one moves none of them.
fn where_shown(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    let picked = show_on(c, w, draft, at);
    let end = also_on(c, w, draft, Rect { y: picked, ..at });
    if end == at.y { end } else { end + GAP }
}

/// Where else the action shows: it changes there too.
fn also_on(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    let read = &w.quick_actions;
    let Some(action) = draft.editing() else { return at.y };
    let places = read.file.surfaces_of(&Placed::Action(action.handle.clone()));
    let others: Vec<&str> = places.into_iter().filter(|s| *s != read.surface).map(Surface::label).collect();
    let Some((last, rest)) = others.split_last() else { return at.y };
    let list = if rest.is_empty() { (*last).to_string() } else { format!("{} and {last}", rest.join(", ")) };
    note(c, at, &format!("Also on {list}. Changes show there too."), c.ui().label)
}

fn does(c: &mut Canvas, w: &Workspace, at: Rect) -> f32 {
    let row = DropdownRow::QuickActionTarget;
    let words = w.dropdown_shows(row);
    let open = w.win().dropdown.as_ref().is_some_and(|list| list.row == row);
    let set = set(c, Face::UiMedium, 12.0, c.ui().label);
    text(c, Rect { h: CONTROL, ..at }, set, "Does");
    let place = Place { right: at.right(), y: at.y, key: row.key(), name: says::target().into(), under: false };
    rows::dropdown(c.s, c.look, c.fonts, place, Dropdown { row, shows: Shows { words: &words, open } });
    at.y + CONTROL
}

fn runs_in(c: &mut Canvas, draft: &QuickActionDraft, at: Rect) -> f32 {
    let Some(chosen) = draft.in_pane() else { return at.y };
    let (words, modes) = match ActionKind::of(&draft.does) {
        ActionKind::Agent => ("Opens in", &InPane::FOR_AGENT[..]),
        _ => ("Runs in", &InPane::FOR_SNIPPET[..]),
    };
    let y = caption(c, at, words);
    let choice = |mode: &InPane| Choice {
        words: mode.label().into(),
        label: format!("{words}: {}", mode.label()),
        hit: Some(Hit::InPane(*mode)),
        on: *mode == chosen,
    };
    let track = Track { height: 34.0, radius: 10.0, fill: Shades::of(c.ui()).tile };
    segments(c, Rect { y, ..at }, track, modes.iter().map(choice).collect()) + GAP
}

/// The surfaces the entry is on itself: not said of one in a group, which goes
/// where its group does, or of an action not made yet.
fn show_on(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    let read = &w.quick_actions;
    if draft.is_new() || read.selected.as_ref().is_some_and(|row| row.parent.is_some()) {
        return at.y;
    }
    let Some(placed) = w.quick_draft_placed() else { return at.y };
    let y = caption(c, at, "Show on");
    let choice = |surface: Surface| {
        let on = read.file.surfaces.list(surface).contains(&placed);
        let refused = if on { None } else { read.file.why_not(surface, &Lifted::Added(placed.clone()), None) };
        let label = match &refused {
            None => format!("Show on: {}", surface.label()),
            Some(why) => format!("Show on: {}: {}", surface.label(), why.words()),
        };
        let hit = refused.is_none().then_some(Hit::ShowOn(surface));
        Choice { words: surface.label().into(), label, hit, on }
    };
    chips(c, Rect { y, ..at }, Surface::UI_ORDER.map(choice).into()) + UNDER
}

fn only_on(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    let y = caption(c, at, "Only on");
    let choice = |name: String| {
        let on = matches!(&draft.machines, Machines::Only(kept) if kept.iter().any(|k| k.to_lowercase() == name.to_lowercase()));
        Choice { words: name.clone(), label: format!("Only on: {name}"), hit: Some(Hit::Machine(name)), on }
    };
    let machines = w.quick_action_machines(&draft.machines).into_iter().map(choice).collect();
    let y = chips(c, Rect { y, ..at }, machines);
    match draft.machines {
        Machines::Every => note(c, Rect { y: y + UNDER, ..at }, "Every machine, unless you pick some.", c.ui().label),
        Machines::Only(_) => y,
    }
}

fn foot(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    let read = &w.quick_actions;
    let plain = |words, label, hit| Button { words, label, hit, kind: Kind::Plain, adds: false };
    if draft.is_new() {
        let to = read.adding_to.as_ref();
        let words = format!("Add to {}", read.file.place_name(read.surface, to.map(String::as_str)));
        let create =
            Button { words: &words, label: "Create quick action", hit: Hit::Create, kind: Kind::Primary, adds: false };
        return buttons(c, at, vec![create, plain("Cancel", "Cancel quick action", Hit::Close)]);
    }
    let Some(row) = &read.selected else { return at.y };
    selected_foot(c, w, row, at)
}

/// What can be done with the entry `row` as a whole.
fn selected_foot(c: &mut Canvas, w: &Workspace, row: &RowAt, at: Rect) -> f32 {
    let file = &w.quick_actions.file;
    let name = w.quick_item(file, &row.placed).name;
    let mut all = Vec::new();
    let (out, loose) = (format!("Move {name} out of its group"), format!("Ungroup {name}"));
    let remove = format!("Remove {name} from {}", file.place_name(w.quick_actions.surface, row.parent.as_deref()));
    let button = |words, label, hit, kind| Button { words, label, hit, kind, adds: false };
    if row.parent.is_some() {
        all.push(button("Move out of group", &out, Hit::MoveOut, Kind::Plain));
    }
    if file.is_group(&row.placed) {
        all.push(button("Ungroup", &loose, Hit::Ungroup, Kind::Plain));
    }
    all.push(button("Remove", &remove, Hit::Remove, Kind::Danger));
    buttons(c, at, all)
}
