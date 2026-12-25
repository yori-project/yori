//! `snippets.toml` read: each `[[snippet]]` that can be used, and where it
//! is in the text. One that can't is reported with its line and costs only
//! itself; a file that isn't snippets at all is one problem.

use super::{Snippet, SnippetTarget, Targeting, changes_direction, kept_command, kept_name, same_name};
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
    /// Where it runs.
    pub targeting: TargetingAt,
}

/// Where the values that say where an entry runs are; `None` for one left
/// out.
#[derive(Debug, Clone, Default)]
pub(super) struct TargetingAt {
    pub machine: Option<Range<usize>>,
    pub target: Option<Range<usize>>,
    pub new_tab: Option<Range<usize>>,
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
    let (targeting, targeting_at) = targeting(text, table)?;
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
        targeting: targeting_at,
    };
    let handle = id.unwrap_or_else(|| said(&name, &command, &targeting));
    Ok((Snippet { handle, name, command, targeting }, at))
}

/// Where the entry runs, and where it says so. A value that can't be used
/// costs the entry: left out, it would run somewhere else than was meant.
fn targeting(text: &str, table: &Table) -> Result<(Targeting, TargetingAt), Problem> {
    let (machine, machine_at) = optional(text, table, "machine", named)?.unzip();
    let (target, target_at) = optional(text, table, "target", named)?.unzip();
    let (new_tab, new_tab_at) = optional(text, table, "new_tab", on_or_off)?.unzip();
    let target = target.as_deref().map_or(SnippetTarget::Focused, SnippetTarget::named);
    let targeting = Targeting::new(machine, target, new_tab.unwrap_or(false));
    Ok((targeting, TargetingAt { machine: machine_at, target: target_at, new_tab: new_tab_at }))
}

/// `key` of `table` as `read` takes it, and where its value is: `None` where
/// the entry leaves it out.
fn optional<T>(
    text: &str,
    table: &Table,
    key: &str,
    read: fn(&Item, &str) -> Result<T, Said>,
) -> Result<Option<(T, Range<usize>)>, Problem> {
    let Some(item) = table.get(key) else { return Ok(None) };
    let at = table.key(key).and_then(|k| k.span()).or(item.span()).unwrap_or_default();
    let value = read(item, key).map_err(|message| Problem { line: Some(line_at(text, at.start)), message })?;
    Ok(Some((value, item.span().unwrap_or_default())))
}

/// `item`, `key`'s value, as a name: text with something in it, and nothing
/// that doesn't show.
fn named(item: &Item, key: &str) -> Result<String, Said> {
    let value = item.as_str().ok_or_else(|| config::not_text(Theirs::code(key)))?;
    if value.trim().is_empty() {
        return Err(config::empty(Theirs::code(key)).into());
    }
    match value.chars().find(|c| c.is_control() || changes_direction(*c)) {
        Some(c) => Err(config::unseen(Theirs::code(key), Theirs::code(format!("U+{:04X}", u32::from(c)))).into()),
        None => Ok(value.to_string()),
    }
}

/// `item`, `key`'s value, as `true` or `false`.
fn on_or_off(item: &Item, key: &str) -> Result<bool, Said> {
    item.as_bool().ok_or_else(|| config::true_or_false(Theirs::code(key)).into())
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

/// What an entry with no usable id is known by. Where it runs counts only
/// when it says so, which keeps the handles of entries that don't.
fn said(name: &str, command: &str, targeting: &Targeting) -> String {
    let mut hasher = DefaultHasher::new();
    (name, command).hash(&mut hasher);
    if !targeting.is_default() {
        targeting.hash(&mut hasher);
    }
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
