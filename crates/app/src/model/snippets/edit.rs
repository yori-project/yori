//! A change to the snippets, made as an edit of the file's own text: only
//! what the change is about is written, at the parser's own positions, so
//! comments, fields this version doesn't know and line ends stay byte for
//! byte. The result is read again, and refused unless it says exactly what
//! was meant.

use super::parse::{EntryAt, Parsed, parse};
use super::{Change, FILE, Snippet, Text, same_name};
use crate::model::toml_text::{BY_HAND, Splice, gap_after, line_break, line_end, quoted, spliced, whole_table};
use std::ops::Range;

/// `text` with `change` made, an entry that needs an id given `id`; an error
/// says why nothing was changed.
pub fn apply(text: &str, change: &Change, id: &str) -> Result<String, String> {
    let parsed = parse(text).map_err(|p| format!("{FILE} {p}; fix it by hand first"))?;
    let (meant, splices) = planned(text, &parsed, change, id)?;
    let new = spliced(text, splices);
    match parse(&new) {
        Ok(read) if read.snippets == meant => Ok(new),
        _ => Err(format!("{FILE} is written in a way this can't be changed in: {BY_HAND}")),
    }
}

/// What the file should say once `change` is made, and the splices that make
/// it.
fn planned(text: &str, parsed: &Parsed, change: &Change, id: &str) -> Result<(Vec<Snippet>, Vec<Splice>), String> {
    let mut meant = parsed.snippets.clone();
    let splices = match change {
        Change::Add(to) => {
            check_name_free(&meant, to, None)?;
            meant.push(said_by(to, id));
            vec![(text.len()..text.len(), new_entry(text, to, id))]
        }
        Change::Edit { from, to } => {
            let i = find(parsed, from)?;
            check_name_free(&meant, to, Some(i))?;
            let at = &parsed.places[i];
            meant[i] = said_by(to, if at.known_by_id { &from.handle } else { id });
            changed_values(text, at, from, to, id)
        }
        Change::Delete(from) => {
            let i = find(parsed, from)?;
            meant.remove(i);
            vec![(whole_entry(text, parsed, &parsed.places[i])?, String::new())]
        }
    };
    Ok((meant, splices))
}

fn said_by(text: &Text, handle: &str) -> Snippet {
    Snippet { handle: handle.into(), name: text.name.clone(), command: text.command.clone() }
}

/// Where `from` is now, if the file still says it as the person saw it.
fn find(parsed: &Parsed, from: &Snippet) -> Result<usize, String> {
    let mut known = parsed.snippets.iter().enumerate().filter(|(_, s)| s.handle == from.handle);
    let (i, now) = known.next().ok_or_else(|| format!("`{}` was changed or deleted in {FILE} meanwhile", from.name))?;
    if known.next().is_some() {
        return Err(format!("{FILE} has `{}` twice, with nothing to tell them apart: {BY_HAND}", from.name));
    }
    if now != from {
        return Err(format!("`{}` was changed in {FILE} meanwhile", from.name));
    }
    Ok(i)
}

/// Refuse a name another entry than `own` has, letter case aside. An entry
/// whose name stays may keep one the file gave to two.
fn check_name_free(snippets: &[Snippet], to: &Text, own: Option<usize>) -> Result<(), String> {
    if own.is_some_and(|i| same_name(&snippets[i].name, &to.name)) {
        return Ok(());
    }
    match snippets.iter().find(|s| same_name(&s.name, &to.name)) {
        Some(other) => Err(format!("another snippet is called `{}`", other.name)),
        None => Ok(()),
    }
}

/// The values of the entry `at` that change as it goes from `from` to `to`,
/// with an id where it has none that can be used.
fn changed_values(text: &str, at: &EntryAt, from: &Snippet, to: &Text, id: &str) -> Vec<Splice> {
    let mut splices = Vec::new();
    if from.name != to.name {
        splices.push((at.name.clone(), quoted(&to.name)));
    }
    if from.command != to.command {
        splices.push((at.command.clone(), quoted(&to.command)));
    }
    match &at.id {
        _ if at.known_by_id => {}
        Some(unusable) => splices.push((unusable.clone(), quoted(id))),
        None => {
            let after = line_end(text, at.header.end);
            splices.push((after..after, format!("id = {}{}", quoted(id), line_break(text))));
        }
    }
    splices
}

/// A new entry, to go at the end of `text`, a blank line after what's there.
fn new_entry(text: &str, to: &Text, id: &str) -> String {
    let (before, end) = (gap_after(text), line_break(text));
    let (id, name, command) = (quoted(id), quoted(&to.name), quoted(&to.command));
    format!("{before}[[snippet]]{end}id = {id}{end}name = {name}{end}command = {command}{end}")
}

/// The lines of the entry `at`, which go with it. An error where something
/// else is written between them.
fn whole_entry(text: &str, parsed: &Parsed, at: &EntryAt) -> Result<Range<usize>, String> {
    whole_table(text, &at.header, &at.spans, &parsed.spans)
        .ok_or_else(|| format!("{FILE} has other settings in the middle of this snippet: {BY_HAND}"))
}
