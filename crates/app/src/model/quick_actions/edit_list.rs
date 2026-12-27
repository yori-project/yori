//! A surface's list changed in the file's text. What this version doesn't
//! know in a list, and every comment, keeps its place.

use super::read_lists::{SIDEBAR, list_item};
use super::{FILE, Placed, Surface};
use crate::model::toml_text::{
    BY_HAND, document, gap_after, line_break, line_end, line_start, problem_of, quoted, spliced,
};
use std::ops::Range;
use toml_edit::Item;

/// A list as the text has it.
struct ListAt {
    /// From its first bracket to past its last.
    array: Range<usize>,
    /// Each entry: what it names, if this version knows, and where it is.
    entries: Vec<(Option<Placed>, Range<usize>)>,
}

/// `text` with the list of `surface`, which shows `before`, showing `after`:
/// those that stay go in their new order into the places they held, a new one
/// goes last.
pub(super) fn arranged(text: &str, surface: Surface, before: &[Placed], after: &[Placed]) -> Result<String, String> {
    if list_at(text, surface)?.is_none() {
        return Ok(with_list(text, surface, after));
    }
    arrange_in(text, before, after, |t| there(t, surface))
}

/// `text` with `items` of `[[action]]` entry `index`, which shows `before`,
/// showing `after` while preserving comments and unknown entries.
pub(super) fn arrange_items(text: &str, index: usize, before: &[Placed], after: &[Placed]) -> Result<String, String> {
    arrange_in(text, before, after, |t| items_there(t, index))
}

/// `text` without `placed` in `items` of `[[action]]` entry `index`.
pub(super) fn remove_from_items(text: &str, index: usize, placed: &Placed) -> Result<String, String> {
    let mut text = text.to_string();
    while let Some(list) = items_at(&text, index)?
        && let Some((_, at)) = list.entries.iter().find(|(p, _)| p.as_ref() == Some(placed))
    {
        text = without_entry(&text, &list.array, at);
    }
    Ok(text)
}

fn arrange_in(
    text: &str,
    before: &[Placed],
    after: &[Placed],
    locate: impl Fn(&str) -> Result<ListAt, String>,
) -> Result<String, String> {
    let text = remove_gone(text, before, after, &locate)?;
    let list = locate(&text)?;
    let held = kept_positions(&list, before);
    let new = after.get(held.len()..).unwrap_or_default();
    let moved = held.iter().zip(after).filter(|((was, _), now)| was != now);
    let splices = moved.map(|((_, at), now)| ((*at).clone(), quoted(&now.word()))).collect();
    let mut text = spliced(&text, splices);
    for placed in new {
        text = with_last(&text, &locate(&text)?, placed);
    }
    Ok(text)
}

fn remove_gone(
    text: &str,
    before: &[Placed],
    after: &[Placed],
    locate: &impl Fn(&str) -> Result<ListAt, String>,
) -> Result<String, String> {
    let mut text = text.to_string();
    for gone in before.iter().filter(|p| !after.contains(p)) {
        while let Some((_, at)) = locate(&text)?.entries.iter().find(|(p, _)| p.as_ref() == Some(gone)) {
            let list = locate(&text)?;
            text = without_entry(&text, &list.array, at);
        }
    }
    Ok(text)
}

fn kept_positions<'a>(list: &'a ListAt, before: &[Placed]) -> Vec<(&'a Placed, &'a Range<usize>)> {
    let mut held = Vec::new();
    for (placed, at) in &list.entries {
        if let Some(placed) = placed
            && before.contains(placed)
            && !held.iter().any(|(p, _)| *p == placed)
        {
            held.push((placed, at));
        }
    }
    held
}

/// `text` without `placed` in the list of `surface`, however often it is
/// there.
pub(super) fn without(text: &str, surface: Surface, placed: &Placed) -> Result<String, String> {
    let mut text = text.to_string();
    while let Some(list) = list_at(&text, surface)?
        && let Some((_, at)) = list.entries.iter().find(|(p, _)| p.as_ref() == Some(placed))
    {
        text = without_entry(&text, &list.array, at);
    }
    Ok(text)
}

/// `text` without a list of `surface`, which then has its default.
pub(super) fn removed(text: &str, surface: Surface) -> Result<String, String> {
    let Some(list) = list_at(text, surface)? else { return Ok(text.to_string()) };
    let lines = line_start(text, list.array.start)..line_end(text, list.array.end);
    Ok(spliced(text, vec![(lines, String::new())]))
}

/// The list of `surface` in `text`, if it has one.
fn list_at(text: &str, surface: Surface) -> Result<Option<ListAt>, String> {
    let document = document(text).map_err(|p| format!("{}; fix it by hand first", problem_of(FILE, p)))?;
    let Some(item) = document.get("surfaces").and_then(|s| list_item(s, surface)) else { return Ok(None) };
    let not_a_list = || format!("`{}` in {FILE} isn't a list: {BY_HAND}", surface.key());
    let list = item.as_array().ok_or_else(not_a_list)?;
    let entries = list.iter().filter_map(|v| Some((v.as_str().and_then(Placed::parse), v.span()?))).collect();
    Ok(Some(ListAt { array: list.span().ok_or_else(not_a_list)?, entries }))
}

/// The list of `surface`, known to be in `text`.
fn there(text: &str, surface: Surface) -> Result<ListAt, String> {
    list_at(text, surface)?.ok_or_else(|| format!("`{}` went from {FILE}: {BY_HAND}", surface.key()))
}

fn items_at(text: &str, index: usize) -> Result<Option<ListAt>, String> {
    let document = document(text).map_err(|p| format!("{}; fix it by hand first", problem_of(FILE, p)))?;
    let Some(table) = document.get("action").and_then(|a| a.as_array_of_tables()).and_then(|a| a.get(index)) else {
        return Ok(None);
    };
    let Some(item) = table.get("items") else { return Ok(None) };
    let not_a_list = || format!("`items` in {FILE} isn't a list: {BY_HAND}");
    let list = item.as_array().ok_or_else(not_a_list)?;
    let entries = list.iter().filter_map(|v| Some((v.as_str().and_then(Placed::parse), v.span()?))).collect();
    Ok(Some(ListAt { array: list.span().ok_or_else(not_a_list)?, entries }))
}

fn items_there(text: &str, index: usize) -> Result<ListAt, String> {
    items_at(text, index)?.ok_or_else(|| format!("`items` went from {FILE}: {BY_HAND}"))
}

/// `text` with a list of `surface`, which has none, showing `list`: under its
/// table's header, or in a table of its own at the end.
fn with_list(text: &str, surface: Surface, list: &[Placed]) -> String {
    let words: Vec<String> = list.iter().map(|p| quoted(&p.word())).collect();
    let end = line_break(text);
    let line = format!("{} = [{}]{end}", surface.key(), words.join(", "));
    let table = if surface.is_row() { format!("surfaces.{SIDEBAR}") } else { "surfaces".to_string() };
    let Some(header) = header(text, surface) else {
        return format!("{text}{}[{table}]{end}{line}", gap_after(text));
    };
    let at = line_end(text, header.end);
    let start = if text[..at].ends_with('\n') { "" } else { end };
    spliced(text, vec![(at..at, format!("{start}{line}"))])
}

/// Where the header of the table the list of `surface` goes in is, if it has
/// one.
fn header(text: &str, surface: Surface) -> Option<Range<usize>> {
    let document = document(text).ok()?;
    let surfaces = document.get("surfaces")?;
    let table = if surface.is_row() { surfaces.get(SIDEBAR)? } else { surfaces };
    let Item::Table(table) = table else { return None };
    if table.is_implicit() || table.is_dotted() { None } else { table.span() }
}

/// `text` with `placed` last in `list`, on a line of its own where the last
/// is.
fn with_last(text: &str, list: &ListAt, placed: &Placed) -> String {
    let word = quoted(&placed.word());
    let Some((_, last)) = list.entries.last() else {
        let at = list.array.start + 1;
        return spliced(text, vec![(at..at, word)]);
    };
    let indent = &text[line_start(text, last.start)..last.start];
    let between = if indent.trim().is_empty() { format!(",{}{indent}", line_break(text)) } else { ", ".into() };
    spliced(text, vec![(last.end..last.end, format!("{between}{word}"))])
}

/// `text` without the entry at `at` of the list at `array`, its comma, and
/// its line where it has one of its own.
fn without_entry(text: &str, array: &Range<usize>, at: &Range<usize>) -> String {
    let inside = array.start + 1..array.end - 1;
    let comma = next_comma(text, at.end..inside.end);
    let mut start = at.start;
    let mut end = comma.map_or(at.end, |c| c + 1);
    if comma.is_none() && text[inside.start..start].trim_end().ends_with(',') {
        // The last: the comma before it goes.
        start = inside.start + text[inside.start..start].trim_end().len() - 1;
    }
    let (line, next) = (line_start(text, start), line_end(text, end));
    let blank = |r: Range<usize>| text[r].trim().is_empty();
    if line > inside.start && next <= inside.end && blank(line..start) && blank(end..next) {
        return spliced(text, vec![(line..next, String::new())]);
    }
    end += text[end..inside.end].len() - text[end..inside.end].trim_start_matches([' ', '\t']).len();
    spliced(text, vec![(start..end, String::new())])
}

/// Where the comma after an entry is in `within`, past any comment.
fn next_comma(text: &str, within: Range<usize>) -> Option<usize> {
    let mut in_comment = false;
    for (i, c) in text[within.clone()].char_indices() {
        match c {
            '\n' => in_comment = false,
            '#' => in_comment = true,
            ',' if !in_comment => return Some(within.start + i),
            _ => {}
        }
    }
    None
}
