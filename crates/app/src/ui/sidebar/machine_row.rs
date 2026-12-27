//! A machine's row in the sidebar: its icon and state, its name and star,
//! and its path's mark and buttons on hover. Its own module as the row
//! that heads each machine's pins, sessions and folders.

use super::icons::{device, machine_icon, star, state_colour};
use super::{text, text_size};
use crate::language::messages::{machines, sidebar};
use crate::language::{Shown, Theirs};
use crate::model::columns::first_columns;
use crate::model::layout::Rect;
use crate::model::machine_row_fit as fit;
use crate::model::machines::{MachineId, MachineView, Reach};
use crate::model::sidebar::{self as rows};
use crate::model::theme::{Rgba, UiColours};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{ActionRow, MoreAnchor, PressedAt};
use crate::ui::canvas::Canvas;
use crate::ui::files::{PlacedRow, draw_placed, place_buttons, push_placed_hits};
use crate::ui::row_look;
use crate::ui::scene::{Look, Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};
use serde_json::{Value, json};
use std::time::SystemTime;

/// One machine's row: dot, name, its state in words, and the star
/// (or, for one that no longer trusts this machine, "Remove…").
pub(super) fn machine_row(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    m: &MachineView,
    row: Rect,
    now: SystemTime,
) {
    let ui = &look.theme.ui;
    let base = text_size(look);
    let target = Target::Machine(m.id.clone());
    if look.hover.as_ref() == Some(&target) {
        s.rect(row, ui.selected.with_alpha(0.6), row_look::RADIUS);
    }
    machine_icon(s, device(m), row.x + 4.0, row.y + (rows::ROW - 16.0) / 2.0, 16.0, state_colour(look, &m.reach));
    let trusted = !matches!(m.reach, Reach::NotTrusted { .. });
    let action_row = ActionRow::Machine { machine: m.id.clone() };
    let placed = machine_placed(w, m, &action_row, row, trusted);
    let row_hovered = is_machine_hovered(w, look, m, &action_row, &placed);
    let mut c = Canvas { s: &mut *s, look, fonts: &mut *fonts };
    let button = if trusted {
        buttons(&mut c, w, MachineButtons { m, row, action_row: &action_row, placed: &placed })
    } else {
        remove_button(&mut c, m, row)
    };
    let button = update_button(&mut c, w, m, (row, button));
    let end = path_mark(c.s, look, m, (row, button.x - 8.0), row_hovered);
    let name_x = row.x + 26.0;
    let said = if rows::machine_two_lines(m) {
        two_lines(&mut c, m, (row, name_x, end), now)
    } else {
        one_line(&mut c, m, (row, name_x, end), (row_hovered, now))
    };
    let name_w = fonts.measure(Face::UiSemibold, base, said.name.text());
    let tooltip = m.tooltip(w.machines.direct_paths);
    let tooltip = if said.words_in_tooltip { fit::with_words(m.meta(now), tooltip) } else { tooltip };
    let tooltip = if said.name.is_cut() { fit::with_words(Some(m.label()), tooltip) } else { tooltip };
    let words = said.words.map(|words| words.text().to_string()).unwrap_or_default();
    s.machine_rows.push(Drawn { machine: m.id.clone(), name: said.name.text().to_string(), words });
    let tooltip = tooltip.map_or_else(Shown::default, |tooltip| look.show(tooltip));
    s.hit_area(Rect::new(row.x, row.y, button.x - row.x, row.h), target, tooltip);
    if trusted {
        push_placed_hits(s, look, &placed);
        let b = Rect::new(name_x + name_w + 2.0, row.y + (rows::ROW - 18.0) / 2.0, 18.0, 18.0);
        star_button(s, (w, look), m, b, row_hovered);
    }
}

fn machine_placed(w: &Workspace, m: &MachineView, action_row: &ActionRow, row: Rect, trusted: bool) -> PlacedRow {
    if !trusted {
        return PlacedRow(Vec::new());
    }
    place_buttons(w, action_row, Rect::new(row.x, row.y, row.w - 2.0, rows::ROW), &m.name, &m.name)
}

fn is_machine_hovered(w: &Workspace, look: &Look, m: &MachineView, action_row: &ActionRow, placed: &PlacedRow) -> bool {
    let fixed = [
        Target::Machine(m.id.clone()),
        Target::Star(m.id.clone()),
        Target::MachineWorktrees(m.id.clone()),
        Target::HiddenFiles(m.id.clone()),
    ];
    fixed.iter().any(|t| look.hover.as_ref() == Some(t))
        || placed.0.iter().any(|s| look.hover.as_ref() == Some(&s.target))
        || w.row_has_quick_menu(action_row)
}

struct MachineButtons<'a> {
    m: &'a MachineView,
    row: Rect,
    action_row: &'a ActionRow,
    placed: &'a PlacedRow,
}

/// A trusted machine's buttons, right to left: its quick actions, the
/// hidden-files eye while folders or pins are open, and its worktrees while
/// it has any. The leftmost.
fn buttons(c: &mut Canvas, w: &Workspace, b: MachineButtons<'_>) -> Rect {
    let btn_y = b.row.y + (rows::ROW - 22.0) / 2.0;
    let mut leftmost = Rect::new(b.row.right() - 6.0, btn_y, 0.0, 22.0);
    if !b.placed.is_empty() {
        let more_open = w.win().quick_more.as_ref().is_some_and(|m| m.from == MoreAnchor::Row(b.action_row.clone()));
        let open_group = w
            .win()
            .quick_group
            .as_ref()
            .filter(|g| g.at == PressedAt::Row(b.action_row.clone()))
            .map(|g| g.id.as_str());
        draw_placed(c, b.placed, more_open, open_group);
        leftmost = Rect::new(b.placed.leftmost(), btn_y, 0.0, 22.0);
    }
    if !b.m.is_shared() {
        leftmost = hidden_files_button(c, w, b.m, leftmost);
    }
    if let Some(count) = w.worktrees_count(&b.m.id) {
        let at = (leftmost.x - 2.0, b.row.y + rows::ROW / 2.0);
        leftmost = crate::ui::worktrees::sidebar_icon(c.s, c.look, c.fonts, (b.m, count), at);
    }
    leftmost
}

/// Left of `right`, while this machine's folders are shown or any of its pins
/// shows its files, the eye for its hidden files. The leftmost.
fn hidden_files_button(c: &mut Canvas, w: &Workspace, m: &MachineView, right: Rect) -> Rect {
    let ui = c.ui();
    let shown = w.folders_shown(&m.id);
    let tree = w.files.trees.get(&m.id);
    if !shown && !tree.is_some_and(|t| t.open_pins().next().is_some()) {
        return right;
    }
    let hidden = tree.is_some_and(|t| t.hidden);
    let e = Rect::new(right.x - 2.0 - 22.0, right.y, 22.0, 22.0);
    let eye = Target::HiddenFiles(m.id.clone());
    if c.look.hover.as_ref() == Some(&eye) {
        c.s.rect(e, ui.selected, 5.0);
    }
    let colour = if hidden { ui.muted } else { ui.pane_bar_text };
    crate::ui::files::eye_icon(c.s, e.x + 5.0, e.y + 5.0, 12.0, !hidden, colour);
    let label =
        if hidden { sidebar::hide_hidden(Theirs::name(&m.name)) } else { sidebar::show_hidden(Theirs::name(&m.name)) };
    c.s.hit_area(e, eye, c.look.show(label));
    e
}

/// "Remove…", for a machine that no longer trusts this one.
fn remove_button(c: &mut Canvas, m: &MachineView, row: Rect) -> Rect {
    let ui = c.ui();
    let small = text_size(c.look) * 11.0 / 13.0;
    let label = c.look.show(machines::remove());
    let tw = c.fonts.measure(Face::UiMedium, small, label.text());
    let b = Rect::new(row.right() - 6.0 - tw - 12.0, row.y + (rows::ROW - 22.0) / 2.0, tw + 12.0, 22.0);
    let hit = Target::RemoveMachine(m.id.clone());
    if c.look.hover.as_ref() == Some(&hit) {
        c.s.rect(b, ui.selected, 5.0);
    }
    let by = baseline(c.fonts, Face::UiMedium, small, b.y, b.h);
    text(c.s, b.x + 6.0, by, Face::UiMedium, small, ui.needs_you_text, label);
    c.s.hit_area(b, hit, c.look.show(machines::remove_machine(Theirs::name(&m.name))));
    b
}

/// "Update" while it runs another version than this app, "Updating…"
/// while it is updated, left of `button`. The leftmost.
fn update_button(c: &mut Canvas, w: &Workspace, m: &MachineView, (row, button): (Rect, Rect)) -> Rect {
    let updating = w.updating(&m.id);
    if !updating && !w.offers_match(m) {
        return button;
    }
    let ui = c.ui();
    let small = text_size(c.look) * 11.0 / 13.0;
    let label = c.look.show(if updating { machines::updating() } else { machines::update() });
    let tw = c.fonts.measure(Face::UiMedium, small, label.text());
    let b = Rect::new(button.x - 6.0 - tw - 12.0, row.y + (rows::ROW - 22.0) / 2.0, tw + 12.0, 22.0);
    let hit = Target::MachineUpdate(m.id.clone());
    let by = baseline(c.fonts, Face::UiMedium, small, b.y, b.h);
    if updating {
        text(c.s, b.x + 6.0, by, Face::UiMedium, small, ui.label, label);
    } else {
        let fill = if c.look.hover.as_ref() == Some(&hit) { ui.selected } else { ui.accent.with_alpha(0.12) };
        c.s.rect(b, fill, 5.0);
        text(c.s, b.x + 6.0, by, Face::UiMedium, small, ui.accent, label);
        c.s.hit_area(b, hit, c.look.show(machines::update_to_match(Theirs::name(&m.name))));
    }
    b
}

/// The star in `b`: filled on the starred machine, an outline on the
/// others only while the row is hovered; over the row, so a click stars
/// it rather than folding the row.
fn star_button(s: &mut Scene, (w, look): (&Workspace, &Look), m: &MachineView, b: Rect, row_hovered: bool) {
    let ui = &look.theme.ui;
    let starred = w.machines.starred().id == m.id;
    let star_t = Target::Star(m.id.clone());
    if starred || row_hovered {
        let colour = if starred {
            ui.focus.with_alpha(1.0)
        } else if look.hover.as_ref() == Some(&star_t) {
            ui.text
        } else {
            ui.pane_bar_text
        };
        star(s, b.x + 3.5, b.y + 3.5, 11.0, starred, colour);
    }
    let label = if starred { sidebar::starred(Theirs::name(&m.name)) } else { sidebar::star(Theirs::name(&m.name)) };
    s.hit_area(b, star_t, look.show(label));
}

/// Room for the star just after the name.
const STAR_ROOM: f32 = 20.0;
/// Between the name and its words.
const WORDS_GAP: f32 = 8.0;

/// A machine's row as drawn (`state`'s `sidebar.machines[].drawn`): its
/// name and its state's words, each as shortened.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// Whose row.
    pub machine: MachineId,
    /// Its name.
    pub name: String,
    /// Its state's words: empty for none.
    pub words: String,
}

/// Add each row's name and words as drawn to `state`'s
/// `sidebar.machines[].drawn`: a check sees the name whole.
pub(crate) fn add_drawn(state: &mut Value, drawn: &[Drawn]) {
    let Some(machines) = state["sidebar"]["machines"].as_array_mut() else { return };
    for d in drawn {
        if let Some(row) = machines.iter_mut().find(|r| r["id"] == d.machine.as_str()) {
            row["drawn"] = json!({"name": d.name, "words": d.words});
        }
    }
}

/// Answering, the machine's path's mark at the row's end, before `end`,
/// while the row is `hovered`; its words are in the tooltip. Its room is kept
/// either way, so the name never shifts under the pointer. Where the row's text
/// ends now.
fn path_mark(s: &mut Scene, look: &Look, m: &MachineView, (row, end): (Rect, f32), hovered: bool) -> f32 {
    let Reach::Online { path, .. } = &m.reach else { return end };
    let place = crate::ui::path_mark::centred(end - 20.0, row.y + rows::ROW / 2.0, 20.0);
    if hovered {
        crate::ui::path_mark::path_mark(s, look, crate::model::machine_path::Mark::of(path), place);
    }
    end - place.w - 8.0
}

/// What a row's name and words came to.
struct Says {
    name: Shown,
    words: Option<Shown>,
    words_in_tooltip: bool,
}

/// The name and, on a line of their own under it, the words, whole: a
/// machine that doesn't trust this one, which says so beside "Remove…".
fn two_lines(c: &mut Canvas, m: &MachineView, (row, name_x, end): (Rect, f32, f32), now: SystemTime) -> Says {
    let (base, small) = (text_size(c.look), text_size(c.look) * 11.0 / 13.0);
    let name = c.fonts.fit_shown(Face::UiSemibold, base, c.look.show(m.label()), (end - name_x - STAR_ROOM).max(0.0));
    let name_b = baseline(c.fonts, Face::UiSemibold, base, row.y, rows::ROW);
    text(c.s, name_x, name_b, Face::UiSemibold, base, c.ui().text, name.clone());
    let words = m.meta(now).map(|words| {
        let room = (row.right() - 6.0 - name_x).max(0.0);
        c.fonts.fit_shown(Face::Ui, small, c.look.show(words), room)
    });
    if let Some(words) = &words {
        let words_b = baseline(c.fonts, Face::Ui, small, row.y + rows::ROW - 4.0, 16.0);
        text(c.s, name_x, words_b, Face::Ui, small, words_colour(c.ui(), m), words.clone());
    }
    Says { name, words, words_in_tooltip: false }
}

/// The name and its words on one line, `name_x`..`end`: the words give way
/// first, shortened or to the tooltip, so the name stays readable
/// (`model::machine_row_fit`).
fn one_line(c: &mut Canvas, m: &MachineView, (row, name_x, end): (Rect, f32, f32), when: (bool, SystemTime)) -> Says {
    let (base, small) = (text_size(c.look), text_size(c.look) * 11.0 / 13.0);
    let forms = fit::word_forms(&m.shown_reach(), when.1, when.0);
    let shown: Vec<Shown> = forms.iter().map(|form| c.look.languages.show(&form.text)).collect();
    let label = c.look.show(m.label());
    let least = first_columns(label.text(), fit::NAME_LEAST_CHARS);
    let measured = fit::Measured {
        room: (end - name_x - STAR_ROOM).max(0.0),
        name: c.fonts.measure(Face::UiSemibold, base, label.text()),
        name_least: c.fonts.measure(Face::UiSemibold, base, least),
        forms: shown.iter().map(|words| c.fonts.measure(Face::Ui, small, words.text())).collect(),
        gap: WORDS_GAP,
    };
    let chosen = fit::fit(&measured);
    let name = c.fonts.fit_shown(Face::UiSemibold, base, label, chosen.name_room);
    let name_b = baseline(c.fonts, Face::UiSemibold, base, row.y, rows::ROW);
    text(c.s, name_x, name_b, Face::UiSemibold, base, c.ui().text, name.clone());
    let words = chosen.form.map(|i| shown[i].clone());
    if let (Some(i), Some(words)) = (chosen.form, &words) {
        let words_b = baseline(c.fonts, Face::Ui, small, row.y, rows::ROW);
        text(c.s, end - measured.forms[i], words_b, Face::Ui, small, words_colour(c.ui(), m), words.clone());
    }
    Says { name, words, words_in_tooltip: fit::words_in_tooltip(&forms, chosen) }
}

/// The words' colour: the needs-you colour for a machine that doesn't
/// trust this one.
fn words_colour(ui: &UiColours, m: &MachineView) -> Rgba {
    if matches!(m.reach, Reach::NotTrusted { .. }) { ui.needs_you_text } else { ui.label }
}
