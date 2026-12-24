//! `snippets.toml` read: each `[[snippet]]` that can be used, and where it
//! is in the text. One that can't is reported with its line and costs only
//! itself; a file that isn't snippets at all is one problem.

use super::{Snippet, kept_command, kept_name, same_name};
use crate::language::messages::{config, snippets as says};
use crate::language::{self, Said, Theirs};
use crate::model::Problem;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::Range;
use toml_edit::{Document, Item, Table};

/// The longest id taken from the file, in characters.
const MAX_ID: usize = 64;

/// A file's snippets, in its order, and what couldn't be used in it.
#[derive(Debug, Default)]
pub struct Parsed {
    /// The snippets.
    pub snippets: Vec<Snippet>,
    /// What's wrong, each with its line.
    pub problems: Vec<Problem>,
    /// Where each snippet is, in the same order.
    pub(super) places: Vec<EntryAt>,
    /// Where each header and value of the whole file is.
    pub(super) spans: Vec<Range<usize>>,
}

/// Where an entry's parts are in the text, in bytes.
#[derive(Debug, Clone)]
pub(super) struct EntryAt {
    /// Its `[[snippet]]`.
    pub header: Range<usize>,
    /// Each header and value it holds, its own header among them.
    pub spans: Vec<Range<usize>>,
    /// Its id's value, if it has one.
    pub id: Option<Range<usize>>,
    /// Whether that id can be used: it is well made, and no entry before it
    /// has it.
    pub known_by_id: bool,
    /// Its name's value.
    pub name: Range<usize>,
    /// Its command's value.
    pub command: Range<usize>,
}

/// Read `text`; an error when it isn't TOML, or `snippet` in it isn't
/// `[[snippet]]` tables.
pub fn parse(text: &str) -> Result<Parsed, Problem> {
    let document = Document::parse(text).map_err(|e| Problem {
        line: e.span().map(|s| line_at(text, s.start)),
        message: Theirs::error(language::readable(e.message().trim())).into(),
    })?;
    let mut parsed = Parsed::default();
    document.iter().for_each(|(_, item)| collect_spans(item, &mut parsed.spans));
    let Some(entries) = document.get("snippet") else { return Ok(parsed) };
    let Some(entries) = entries.as_array_of_tables() else {
        let line = entries.span().map(|s| line_at(text, s.start));
        return Err(Problem { line, message: says::own_table().into() });
    };
    let mut ids = HashSet::new();
    for table in entries.iter() {
        match entry(text, table, &mut ids, &mut parsed.problems) {
            Ok((snippet, at)) => {
                let twin = parsed.snippets.iter().any(|s| same_name(&s.name, &snippet.name));
                if twin {
                    let message = says::name_taken(Theirs::name(&snippet.name)).into();
                    parsed.problems.push(Problem { line: Some(line_at(text, at.name.start)), message });
                }
                parsed.snippets.push(snippet);
                parsed.places.push(at);
            }
            Err(problem) => parsed.problems.push(problem),
        }
    }
    Ok(parsed)
}

/// One entry, and where it is. An id that can't be used is reported, and
/// the entry kept without it.
fn entry(
    text: &str,
    table: &Table,
    ids: &mut HashSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<(Snippet, EntryAt), Problem> {
    let header = table.span().unwrap_or_default();
    let (name, name_at) = string(text, table, &header, "name", kept_name)?;
    let (command, command_at) = string(text, table, &header, "command", kept_command)?;
    let id = match usable_id(table, ids) {
        Ok(id) => id,
        Err(message) => {
            let at = table.key("id").and_then(|k| k.span()).unwrap_or(header.clone());
            problems.push(Problem { line: Some(line_at(text, at.start)), message });
            None
        }
    };
    let mut spans = Vec::new();
    collect_table_spans(table, &mut spans);
    let at = EntryAt {
        header,
        spans,
        id: table.get("id").and_then(Item::span),
        known_by_id: id.is_some(),
        name: name_at,
        command: command_at,
    };
    let handle = id.unwrap_or_else(|| said(&name, &command));
    Ok((Snippet { handle, name, command }, at))
}

/// `key` of `table`, a string that `kept` takes, and where its value is.
fn string(
    text: &str,
    table: &Table,
    header: &Range<usize>,
    key: &str,
    kept: fn(&str) -> Result<String, Said>,
) -> Result<(String, Range<usize>), Problem> {
    let at = table.key(key).and_then(|k| k.span()).unwrap_or(header.clone());
    let problem = |message: Said| Problem { line: Some(line_at(text, at.start)), message };
    let Some(item) = table.get(key) else { return Err(problem(says::no_key(Theirs::code(key)).into())) };
    let Some(value) = item.as_str() else { return Err(problem(config::not_text(Theirs::code(key)).into())) };
    let value = kept(value).map_err(problem)?;
    Ok((value, item.span().unwrap_or_default()))
}

/// The entry's id if it has one: an error for one that can't be used, or
/// that an entry before it has.
fn usable_id(table: &Table, ids: &mut HashSet<String>) -> Result<Option<String>, Said> {
    let Some(item) = table.get("id") else { return Ok(None) };
    let well_made = |id: &&str| {
        (1..=MAX_ID).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    };
    let Some(id) = item.as_str().filter(well_made) else {
        return Err(says::id_is(Theirs::number(MAX_ID)).into());
    };
    if !ids.insert(id.to_string()) {
        return Err(says::id_taken(Theirs::code(id)).into());
    }
    Ok(Some(id.to_string()))
}

/// What an entry with no usable id is known by.
fn said(name: &str, command: &str) -> String {
    let mut hasher = DefaultHasher::new();
    (name, command).hash(&mut hasher);
    format!("~{:016x}", hasher.finish())
}

/// The 1-based line `at` is on in `text`.
fn line_at(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|b| **b == b'\n').count() + 1
}

/// Each header and value under `item`.
fn collect_spans(item: &Item, spans: &mut Vec<Range<usize>>) {
    match item {
        Item::None => {}
        Item::Value(value) => spans.extend(value.span()),
        Item::Table(table) => collect_table_spans(table, spans),
        Item::ArrayOfTables(tables) => tables.iter().for_each(|t| collect_table_spans(t, spans)),
    }
}

fn collect_table_spans(table: &Table, spans: &mut Vec<Range<usize>>) {
    spans.extend(table.span());
    table.iter().for_each(|(_, item)| collect_spans(item, spans));
}
