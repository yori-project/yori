//! An `[[action]]` written, changed or taken out, in the file's text.

use super::parse::{EntryAt, Parsed};
use super::{Agent, ChosenIcon, Definition, Does, FILE, Machines, Placed, Runs};
use crate::model::toml_text::{
    BY_HAND, Splice, gap_after, line_break, line_end, line_start, quoted, spliced, whole_table,
};

/// Every key the app writes after an entry's id, in the order a new entry has
/// them.
const KEYS: [&str; 12] = [
    "label",
    "kind",
    "snippet",
    "agent",
    "panel",
    "extension",
    "builtin",
    "items",
    "in_pane",
    "icon",
    "tint",
    "machines",
];
/// Those only a snippet's action reads, which stay in the file when it
/// becomes another kind.
const LOOK: [&str; 2] = ["icon", "tint"];

/// A new entry, to go at the end of `text`, a blank line after what's there.
pub(super) fn new_entry(text: &str, to: &Definition, id: &str) -> String {
    let end = line_break(text);
    let mut entry = format!("{}[[action]]{end}id = {}{end}", gap_after(text), quoted(id));
    for key in KEYS {
        if let Some(value) = value(to, key) {
            entry.push_str(&format!("{key} = {value}{end}"));
        }
    }
    entry
}

/// `text` with the entry `at`, which says `from`, saying `to`. When both are
/// groups, `items` is left untouched so `edit_list::arrange_items` can
/// preserve comments and unknown entries.
pub(super) fn edited(text: &str, at: &EntryAt, from: &Definition, to: &Definition) -> String {
    let keep_items = from.does.is_group() && to.does.is_group();
    let mut splices: Vec<Splice> = Vec::new();
    // Last first: of the lines put in at one place, the first given ends up
    // last.
    let diff = EntryDiff { from, to };
    for (i, key) in KEYS.iter().enumerate().rev() {
        if keep_items && *key == "items" {
            continue;
        }
        if let Some(splice) = key_splice(text, at, &diff, i, key) {
            splices.push(splice);
        }
    }
    spliced(text, splices)
}

struct EntryDiff<'a> {
    from: &'a Definition,
    to: &'a Definition,
}

fn key_splice(text: &str, at: &EntryAt, diff: &EntryDiff<'_>, i: usize, key: &str) -> Option<Splice> {
    let (was, now) = (value(diff.from, key), value(diff.to, key));
    if was == now {
        return None;
    }
    match (at.values.get(key), now) {
        (Some(there), Some(now)) => Some((there.clone(), now)),
        (Some(_), None) if LOOK.contains(&key) => None,
        (Some(there), None) => Some((line_start(text, there.start)..line_end(text, there.end), String::new())),
        (None, Some(now)) => Some(new_line(text, at, &KEYS[..i], key, &now)),
        (None, None) => None,
    }
}

/// Give an entry that lacks a usable `id` the explicit id `id`.
pub(super) fn assign_id(text: &str, at: &EntryAt, id: &str) -> String {
    let quoted_id = quoted(id);
    let splice = match at.values.get("id") {
        Some(there) => (there.clone(), quoted_id),
        None => new_line(text, at, &[], "id", &quoted_id),
    };
    spliced(text, vec![splice])
}

/// The line `key = value`, after the last there is of `before`, else first.
fn new_line(text: &str, at: &EntryAt, before: &[&str], key: &str, value: &str) -> Splice {
    let id_first = at.values.get("id").filter(|_| !before.is_empty());
    let after = before.iter().rev().find_map(|k| at.values.get(*k)).or(id_first).unwrap_or(&at.header);
    let place = line_end(text, after.end);
    let end = line_break(text);
    let start = if text[..place].ends_with('\n') { "" } else { end };
    (place..place, format!("{start}{key} = {value}{end}"))
}

/// `text` without the entry `at`.
pub(super) fn without(text: &str, parsed: &Parsed, at: &EntryAt) -> Result<String, String> {
    let entry = whole_table(text, &at.header, &at.spans, &parsed.spans)
        .ok_or_else(|| format!("{FILE} has other settings in the middle of this quick action: {BY_HAND}"))?;
    let was_last = entry.end == text.len();
    let left = spliced(text, vec![(entry, String::new())]);
    // The blank line before the file's last entry was the entry's.
    let kept = left.trim_end_matches(['\r', '\n']);
    if !was_last || kept.is_empty() {
        return Ok(left);
    }
    Ok(format!("{kept}{}", line_break(text)))
}

/// What `definition` has at `key`, as TOML.
fn value(definition: &Definition, key: &str) -> Option<String> {
    let does = &definition.does;
    match key {
        "label" => Some(quoted(&definition.label)),
        "kind" => Some(quoted(does.kind())),
        "machines" => machines(&definition.machines),
        "items" => match does {
            Does::Group { items, .. } => Some(placed_list(items)),
            _ => None,
        },
        _ => target_value(does, key).or_else(|| look_value(does, key)).map(quoted),
    }
}

fn target_value<'a>(does: &'a Does, key: &str) -> Option<&'a str> {
    Some(match (key, does) {
        ("snippet", Does::Snippet { id, .. }) => id,
        ("agent", Does::Agent { agent: Agent::Favourite, .. }) => "favourite",
        ("agent", Does::Agent { agent: Agent::Entry(id), .. }) => id,
        ("panel", Does::Panel(panel)) => panel.word(),
        ("extension", Does::Extension(repository)) => repository,
        ("builtin", Does::Builtin(builtin)) => builtin.word(),
        ("in_pane", Does::Snippet { runs: Runs::Sent, .. }) => "send",
        ("in_pane", Does::Snippet { runs: Runs::In(opens), .. } | Does::Agent { opens, .. }) => opens.word(),
        _ => return None,
    })
}

fn look_value<'a>(does: &'a Does, key: &str) -> Option<&'a str> {
    let (icon, tint) = match does {
        Does::Snippet { icon, tint, .. } | Does::Group { icon, tint, .. } => (icon, tint),
        _ => return None,
    };
    Some(match (key, icon) {
        ("icon", ChosenIcon::Glyph(glyph)) => glyph.word(),
        ("icon", ChosenIcon::File(file)) => file,
        ("tint", _) => tint.word(),
        _ => return None,
    })
}

fn placed_list(items: &[Placed]) -> String {
    format!("[{}]", items.iter().map(|p| quoted(&p.word())).collect::<Vec<_>>().join(", "))
}

fn machines(machines: &Machines) -> Option<String> {
    match machines {
        Machines::Every => None,
        Machines::Only(names) => Some(format!("[{}]", names.iter().map(|n| quoted(n)).collect::<Vec<_>>().join(", "))),
    }
}
