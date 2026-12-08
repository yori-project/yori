//! The sidebar's files under each machine: "Pinned" with
//! its pins and groups (28 px rows, a folder mark, the count when not hovered, a hovered pin's
//! quick actions), "~ (all folders)", and the expanded folder tree, which
//! has no board: 26 px rows indented
//! 14 px a level, a chevron and folder mark for folders, a page mark for
//! files, and on hover a folder's Pin, New terminal tab here and Copy
//! path. Renaming a group is a field in its row; dragging a pin
//! onto another outlines the row it would join.

use super::canvas::{Canvas, Type};
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::model::files::pin_name;
use crate::model::layout::Rect;
use crate::model::sidebar::{CHILD, INDENT, Row};
use crate::model::theme::Rgba;
use crate::model::workspace::{EditorState, Workspace};
pub(super) use icons::{STROKE, chevron, code_icon, eye_icon, file_icon, folder_icon, pin_icon};
use icons::{copy_icon, group_icon};
pub(crate) use icons::{prompt_icon, terminal_icon};
pub use pin_drop::{PinDrop, drop_target, in_group, joins, pin_drop};
use tree_entry::{Entry, Lit, entry_x, words};
use yori_client::{GroupId, PinId, PinItem};

mod icons;
mod pin_drop;
pub(super) mod tree_entry;

/// What the sidebar draws besides the model: the field a group is being
/// renamed in, and the pin being dragged and what it's over.
#[derive(Debug, Clone, Default)]
pub struct Editing<'a> {
    /// A group being renamed, and the text so far.
    pub renaming: Option<(GroupId, &'a str)>,
    /// A pin being dragged, and the pin or group it would join.
    pub dragging: Option<(PinId, Option<PinItem>)>,
    /// Where a pin or group being dragged would go between rows: the
    /// accent's line drawn there.
    pub line: Option<Rect>,
}

fn text(s: &mut Scene, x: f32, baseline: f32, face: Face, size: f32, colour: Rgba, text: String) {
    s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text });
}

/// One files row of the sidebar, in `row`.
pub(super) fn row(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, r: &Row, row: Rect, e: &Editing) {
    let ui = &look.theme.ui;
    let base = super::sidebar::text_size(look);
    let small = base * 11.0 / 13.0;
    let name_of = |m: &crate::model::machines::MachineId| w.machines.get(m).map(|m| m.name.clone()).unwrap_or_default();
    match r {
        Row::Pin { machine, pin, folder, group } => {
            // In a group, its icon under the group's name.
            let x = row.x + if group.is_some() { CHILD } else { 0.0 };
            let r = Rect::new(x, row.y, row.right() - x, row.h);
            let name = pin_name(folder);
            let on = name_of(machine);
            let target = Target::Pin { machine: machine.clone(), pin: *pin };
            let quick = Target::PinTerminal { machine: machine.clone(), pin: *pin };
            let agent_t = Target::PinAgent { machine: machine.clone(), pin: *pin };
            let editor_t = Target::PinEditor { machine: machine.clone(), pin: *pin };
            let unpin_t = Target::PinUnpin { machine: machine.clone(), pin: *pin };
            let hovered =
                [&target, &quick, &agent_t, &editor_t, &unpin_t].iter().any(|t| look.hover.as_ref() == Some(*t));
            let lifted = e.dragging.is_some_and(|(p, _)| p == *pin);
            let onto = e.dragging.is_some_and(|(p, over)| p != *pin && over == Some(PinItem::Pin(*pin)));
            if hovered && !lifted {
                s.rect(r, ui.selected.with_alpha(0.8), super::row_look::RADIUS);
            }
            if onto {
                s.boxed(r, ui.selected.with_alpha(0.8), ui.accent, 1.0, super::row_look::RADIUS);
            }
            let alpha = if lifted { 0.5 } else { 1.0 };
            let missing = w.files.missing.contains(&(machine.clone(), folder.clone()));
            // Its pushpin, filled: a click unpins it.
            let unpin_rect = Rect::new(r.x + 1.0, r.y + (r.h - 22.0) / 2.0, 22.0, 22.0);
            if look.hover.as_ref() == Some(&unpin_t) {
                s.rect(unpin_rect, ui.selected, 5.0);
            }
            let pin_colour = if look.hover.as_ref() == Some(&unpin_t) {
                ui.text
            } else if hovered {
                ui.muted
            } else {
                ui.label
            };
            pin_icon(s, unpin_rect.x + 6.0, unpin_rect.y + 6.0, 10.0, true, pin_colour.with_alpha(alpha));
            let mut end = r.right() - 4.0;
            // When not hovered, that it's missing (no count: its sessions
            // are under it); hovered, its quick actions, left
            // to right: the editor (its own mark, else the
            // code icon), a terminal tab, the favourite or most-used agent
            // (its own mark); one not installed isn't drawn.
            let agent = w.pin_agent(machine);
            // On another machine, over SSH: asking for its address while it
            // has none, disabled while the editor can't take its port.
            let editor_state = w.pin_editor(machine);
            let editor = editor_state.map(|(e, _)| e);
            // Placed right to left: the agent, the terminal, the editor.
            let agent_rect = agent.map(|_| Rect::new(end - 22.0, r.y + (r.h - 22.0) / 2.0, 22.0, 22.0));
            let after_agent = agent_rect.map_or(end, |a| a.x - 2.0);
            let quick_rect = Rect::new(after_agent - 22.0, r.y + (r.h - 22.0) / 2.0, 22.0, 22.0);
            let editor_rect =
                editor.map(|_| Rect::new(quick_rect.x - 2.0 - 22.0, r.y + (r.h - 22.0) / 2.0, 22.0, 22.0));
            let leftmost = editor_rect.map_or(quick_rect.x, |e| e.x);
            if hovered {
                if look.hover.as_ref() == Some(&quick) {
                    s.rect(quick_rect, ui.selected, 5.0);
                }
                terminal_icon(s, quick_rect.x + 5.0, quick_rect.y + 5.0, 12.0, ui.secondary);
                let disabled = matches!(editor_state, Some((_, EditorState::CantTakePort)));
                for (rect, entry, t, off) in
                    [(agent_rect, agent, &agent_t, false), (editor_rect, editor, &editor_t, disabled)]
                {
                    if let (Some(rect), Some(entry)) = (rect, entry) {
                        if look.hover.as_ref() == Some(t) && !off {
                            s.rect(rect, ui.selected, 5.0);
                        }
                        let icon = Rect::new(rect.x + 4.0, rect.y + 4.0, 14.0, 14.0);
                        let is_editor = entry.kind == crate::model::catalog::Kind::Editor;
                        if is_editor && entry.mark.icon.is_none() {
                            let colour = if off { ui.label.with_alpha(0.5) } else { ui.secondary };
                            code_icon(s, icon.x + 1.0, icon.y + 1.0, 12.0, colour);
                        } else {
                            let mark = if off { entry.mark.dulled() } else { entry.mark.clone() };
                            super::scene::mark(s, fonts, look, &mark, icon);
                        }
                    }
                }
                end = leftmost - 4.0;
            } else if missing {
                let meta = "missing".to_string();
                let mw = fonts.measure(Face::Ui, small, &meta);
                let b = baseline(fonts, Face::Ui, small, r.y, r.h);
                text(s, end - 2.0 - mw, b, Face::Ui, small, ui.needs_you_text, meta);
                end -= mw + 10.0;
            }
            let nx = r.x + 6.0 + 12.0 + 8.0;
            let shown = fonts.fit(Face::Ui, base, &name, (end - nx).max(0.0));
            let colour = if hovered { ui.text } else { ui.secondary };
            text(s, nx, baseline(fonts, Face::Ui, base, r.y, r.h), Face::Ui, base, colour.with_alpha(alpha), shown);
            s.hit_area(r, target, format!("Pin {name} on {on}: new terminal tab here"));
            // The quick action's place takes its click whenever the row is
            // hovered (the pointer is there), drawn or not yet.
            s.hit_area(quick_rect, quick, format!("New terminal in {name} on {on}"));
            if let (Some(rect), Some(e)) = (agent_rect, agent) {
                s.hit_area(rect, agent_t, w.pin_agent_tip(e, &name, &on));
            }
            if let (Some(rect), Some((e, state))) = (editor_rect, editor_state) {
                s.hit_area(rect, editor_t, format!("Open {name} in {}{}", e.name, state.suffix(&e.name, &on)));
            }
            s.hit_area(unpin_rect, unpin_t, format!("Unpin {name} on {on}"));
        }
        Row::Group { machine, group, name, collapsed } => {
            let on = name_of(machine);
            let target = Target::Group { machine: machine.clone(), group: *group };
            // No quick actions: a group only arranges pins.
            let hovered = look.hover.as_ref() == Some(&target);
            let onto = e.dragging.is_some_and(|(_, over)| over == Some(PinItem::Group(*group)));
            if hovered {
                s.rect(row, ui.selected.with_alpha(0.8), super::row_look::RADIUS);
            }
            if onto {
                s.boxed(row, ui.selected.with_alpha(0.8), ui.accent, 1.0, super::row_look::RADIUS);
            }
            group_icon(s, row.x + 6.0, row.y + (row.h - 11.0) / 2.0, 11.0, ui.label);
            let nx = row.x + 26.0;
            let end = row.right() - 4.0;
            if let Some((_, typed)) = e.renaming.filter(|(g, _)| g == group) {
                // Renaming: a field in the row,
                // the accent's ring, the caret after the text.
                let field =
                    Rect::new(nx - 4.0, row.y + (row.h - 22.0) / 2.0, (row.right() - 6.0 - nx + 4.0).max(0.0), 22.0);
                s.boxed(field, ui.field, ui.accent, 1.0, 5.0);
                let shown = fonts.fit(Face::UiMedium, base, typed, (field.w - 14.0).max(0.0));
                let tw = fonts.measure(Face::UiMedium, base, &shown);
                let b = baseline(fonts, Face::UiMedium, base, row.y, row.h);
                text(s, nx, b, Face::UiMedium, base, ui.text, shown);
                s.rect(Rect::new(nx + tw + 1.0, row.y + (row.h - 14.0) / 2.0, 1.5, 14.0), ui.accent, 0.0);
                s.hit_area(field, Target::GroupName { machine: machine.clone(), group: *group }, "");
                return;
            }
            // No words: its icon says it's a group, and whether its pins
            // show under it whether it's open.
            let _ = collapsed;
            let shown = fonts.fit(Face::UiMedium, base, name, (end - nx).max(0.0));
            let colour = if hovered { ui.text } else { ui.secondary };
            text(s, nx, baseline(fonts, Face::UiMedium, base, row.y, row.h), Face::UiMedium, base, colour, shown);
            s.hit_area(row, target, format!("Group {name} on {on}: double-click to rename"));
        }
        Row::Entry { machine, path, name, folder, expanded, depth } => {
            let on = name_of(machine);
            // Home's entries under the machine's name, each
            // level's chevron under its folder's icon.
            let x = row.x + INDENT * (*depth as f32);
            let r = Rect::new(x, row.y, (row.right() - x).max(0.0), row.h);
            let target = Target::Entry { machine: machine.clone(), path: path.clone(), folder: *folder };
            let pin_t = Target::EntryPin { machine: machine.clone(), path: path.clone() };
            let term_t = Target::EntryTerminal { machine: machine.clone(), path: path.clone() };
            let copy_t = Target::EntryCopy { machine: machine.clone(), path: path.clone() };
            let hovered = [&target, &pin_t, &term_t, &copy_t].iter().any(|t| look.hover.as_ref() == Some(*t));
            let open = w.shown_viewer().is_some_and(|(_, v)| &v.machine == machine && &v.path == path);
            let lit = match (open, hovered) {
                (true, _) => Lit::Shown,
                (false, true) => Lit::Hovered,
                (false, false) => Lit::Plain,
            };
            let entry = Entry { row: r, x: entry_x(r, 0), name, folder: *folder, expanded: *expanded, lit };
            let nx = entry.icons(&mut Canvas { s, look, fonts });
            let mut end = r.right() - 4.0;
            // Hovered: Copy path, and for a folder New terminal tab here
            // and Pin (Unpin, once pinned), right to left.
            let mut buttons = vec![(copy_t, format!("Copy path of {name} on {on}"), Glyph::Copy)];
            if *folder {
                let full = w.full_path(machine, path);
                let pinned = w.pin_of_folder(machine, &full).is_some();
                buttons.push((term_t, format!("New terminal tab here: {name} on {on}"), Glyph::Terminal));
                let label = if pinned { format!("Unpin {name} on {on}") } else { format!("Pin {name} on {on}") };
                buttons.push((pin_t, label, Glyph::Pin(pinned)));
            }
            for (t, label, glyph) in buttons {
                let b = Rect::new(end - 22.0, r.y + (r.h - 22.0) / 2.0, 22.0, 22.0);
                if hovered {
                    if look.hover.as_ref() == Some(&t) {
                        s.rect(b, ui.selected, 5.0);
                    }
                    match glyph {
                        Glyph::Copy => copy_icon(s, b.x + 5.5, b.y + 5.5, 11.0, ui.muted),
                        Glyph::Terminal => terminal_icon(s, b.x + 5.0, b.y + 5.0, 12.0, ui.muted),
                        Glyph::Pin(on) => pin_icon(s, b.x + 5.0, b.y + 5.0, 12.0, on, ui.muted),
                    }
                }
                s.hit_area(b, t, label);
                end = b.x - 2.0;
            }
            let name_end = if hovered { end } else { r.right() - 6.0 };
            entry.name(&mut Canvas { s, look, fonts }, base, nx, name_end);
            let kind = if *folder { "Folder" } else { "File" };
            // The row under its buttons, so they're on top.
            let at = s.hits.len() - if *folder { 3 } else { 1 };
            s.hits.insert(at, super::scene::Hit { rect: r, target, label: format!("{kind} {name} on {on}") });
        }
        Row::EntryMore { machine, folder, hidden, depth } => {
            let target = Target::EntryMore { machine: machine.clone(), folder: folder.clone() };
            let more = format!("{hidden} more");
            let colour = if look.hover.as_ref() == Some(&target) { ui.text } else { ui.label };
            words(&mut Canvas { s, look, fonts }, row, *depth, Type { face: Face::Ui, size: small, colour }, &more);
            let shown = if folder.is_empty() { "~".to_string() } else { folder.clone() };
            s.hit_area(row, target, format!("Show {more} in {shown} on {}", name_of(machine)));
        }
        Row::EntryNote { text, depth, .. } => {
            let set = Type { face: Face::Ui, size: small, colour: ui.label };
            words(&mut Canvas { s, look, fonts }, row, *depth, set, text);
        }
        _ => {}
    }
}

/// A folder button on a machine's row (the board's): filled while its
/// folders are shown.
pub(super) fn folders_button(s: &mut Scene, look: &Look, b: Rect, shown: bool, hovered: bool) {
    let ui = &look.theme.ui;
    if shown || hovered {
        s.rect(b, ui.selected, 5.0);
    }
    folder_icon(s, b.x + 5.0, b.y + 5.0, 12.0, if shown || hovered { ui.text } else { ui.label });
}

enum Glyph {
    Copy,
    Terminal,
    Pin(bool),
}
