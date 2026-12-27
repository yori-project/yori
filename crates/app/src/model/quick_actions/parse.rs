//! `actions.toml` read: each `[[action]]` that can be used, where it is in
//! the text, and what each surface shows. What can't be used is reported with
//! its line and costs only itself; a file that isn't actions at all is one
//! problem.

use super::icon_file::is_icon_file;
use super::{
    Action, Agent, Builtin, ChosenIcon, Definition, Does, FILE, Glyph, MAX_ACTIONS, MAX_PLACED, Machines, Opens, Panel,
    Placed, Runs, Surfaces, Tint, kept_group_label, kept_label, read_lists,
};
use crate::language::Said;
use crate::model::Problem;
use crate::model::catalog;
use crate::model::entry_id::{handle_of, is_well_made, usable_id};
use crate::model::toml_text::{collect_spans, collect_table_spans, document, line_at, problem_of};
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use toml_edit::Table;

/// The repositories an extension comes from.
pub(crate) const REPOSITORIES: &str = "https://github.com/";

/// A file's actions and lists, and what couldn't be used in it.
#[derive(Debug, Default)]
pub struct Parsed {
    /// The actions, in the file's order.
    pub actions: Vec<Action>,
    /// What each surface shows.
    pub surfaces: Surfaces,
    /// What's wrong, each with its line.
    pub problems: Vec<Problem>,
    /// Where each action is, in the same order.
    pub(super) places: Vec<EntryAt>,
    /// Where each header and value of the whole file is.
    pub(super) spans: Vec<Range<usize>>,
    /// How many `[[action]]` there are, usable or not.
    pub(super) entries: usize,
}

/// Where an entry's parts are in the text, in bytes.
#[derive(Debug, Clone)]
pub(super) struct EntryAt {
    /// Its `[[action]]`.
    pub header: Range<usize>,
    /// Its raw 0-based index among all `[[action]]` tables in the file
    /// (including unreadable ones), so TOML edits address the exact table.
    pub table_index: usize,
    /// Each header and value it holds, its own header among them.
    pub spans: Vec<Range<usize>>,
    /// Whether its id can be used: it is well made, and no entry before it
    /// has it.
    pub known_by_id: bool,
    /// The value of each key it has.
    pub values: BTreeMap<String, Range<usize>>,
}

/// Read `text`; an error when it isn't TOML, or `action` in it isn't
/// `[[action]]` tables. A list that can't be read stays as in `last`.
pub fn parse(text: &str, last: &Surfaces) -> Result<Parsed, Problem> {
    let document = document(text)?;
    let mut parsed = Parsed::default();
    document.iter().for_each(|(_, item)| collect_spans(item, &mut parsed.spans));
    let mut unusable = HashSet::new();
    if let Some(item) = document.get("action") {
        let Some(entries) = item.as_array_of_tables() else {
            let line = item.span().map(|s| line_at(text, s.start));
            return Err(Problem {
                line,
                message: Said::AsSent("each quick action goes under an `[[action]]` of its own".into()),
            });
        };
        parsed.entries = entries.len();
        read_actions(text, entries.iter(), &mut parsed, &mut unusable);
        validate_groups(text, &mut parsed, &unusable);
    }
    let known = read_lists::Known { actions: &parsed.actions, unusable: &unusable };
    let (surfaces, problems) = read_lists::read(text, document.get("surfaces"), &known, last);
    parsed.surfaces = surfaces;
    parsed.problems.extend(problems);
    Ok(parsed)
}

/// Each entry of `tables` into `parsed`; the ids of those that can't be used
/// into `unusable`.
fn read_actions<'t>(
    text: &str,
    tables: impl Iterator<Item = &'t Table>,
    parsed: &mut Parsed,
    unusable: &mut HashSet<String>,
) {
    let mut ids = HashSet::new();
    for (i, table) in tables.enumerate() {
        let entry = Entry { text, table };
        let read = match i {
            _ if i < MAX_ACTIONS => entry.definition(),
            _ => Err(entry.problem("label", format!("only the first {MAX_ACTIONS} quick actions are read"))),
        };
        let definition = match read {
            Ok((definition, problems)) => {
                parsed.problems.extend(problems);
                definition
            }
            Err(problem) => {
                parsed.problems.push(problem);
                unusable.extend(table.get("id").and_then(|id| id.as_str()).map(str::to_string));
                continue;
            }
        };
        let id = usable_id(table, "quick action", &mut ids).unwrap_or_else(|message| {
            parsed.problems.push(entry.problem("id", message));
            None
        });
        parsed.places.push(entry.place(id.is_some(), i));
        parsed.actions.push(Action { handle: id.unwrap_or_else(|| handle_of(&definition)), definition });
    }
}

/// One `[[action]]` of `text`.
struct Entry<'a> {
    text: &'a str,
    table: &'a Table,
}

impl Entry<'_> {
    /// What it says, and what in that couldn't be used but is made up for.
    /// An error costs the entry.
    fn definition(&self) -> Result<(Definition, Vec<Problem>), Problem> {
        let kind = self.needed("kind")?;
        let label = if kind == "group" {
            kept_group_label(self.text_of("label")?.unwrap_or_default())
        } else {
            kept_label(self.needed("label")?)
        }
        .map_err(|why| self.problem("label", why))?;
        let mut problems = Vec::new();
        let does = self.does_of(kind, &mut problems)?;
        Ok((Definition { label, does, machines: self.machines()? }, problems))
    }

    fn does_of(&self, kind: &str, problems: &mut Vec<Problem>) -> Result<Does, Problem> {
        match kind {
            "snippet" => self.snippet(problems),
            "agent" => self.agent(),
            "panel" => Ok(Does::Panel(self.needed_word("panel", Panel::parse)?)),
            "extension" => Ok(Does::Extension(self.needed_word("extension", repository)?)),
            "builtin" => Ok(Does::Builtin(self.needed_word("builtin", Builtin::parse)?)),
            "group" => self.group(problems),
            other => Err(self.problem("kind", format!("this version has no quick action of the kind `{other}`"))),
        }
    }

    fn snippet(&self, problems: &mut Vec<Problem>) -> Result<Does, Problem> {
        let id = self.needed_word("snippet", |id| is_well_made(id).then(|| id.to_string()))?;
        let runs = |word: &str| match word {
            "send" => Some(Runs::Sent),
            other => Opens::parse(other).map(Runs::In),
        };
        let runs = self.word("in_pane", runs)?.unwrap_or(Runs::Sent);
        let (icon, tint) = self.read_look(problems);
        Ok(Does::Snippet { id, runs, icon, tint })
    }

    fn group(&self, problems: &mut Vec<Problem>) -> Result<Does, Problem> {
        let Some(item) = self.table.get("items") else {
            return Err(self.problem("items", "this quick action group has no `items`".into()));
        };
        let Some(array) = item.as_array().filter(|a| a.iter().all(|v| v.is_str())) else {
            return Err(self.problem("items", "`items` is a list of quick actions, each in quotes".into()));
        };
        let mut items = Vec::new();
        for value in array {
            let word = value.as_str().unwrap_or_default();
            let line = value.span().map(|s| line_at(self.text, s.start));
            match Placed::parse(word) {
                None => problems.push(Problem {
                    line,
                    message: Said::AsSent(format!("this version has no quick action `{word}`")),
                }),
                Some(entry) if items.contains(&entry) => {
                    problems.push(Problem { line, message: Said::AsSent(format!("`{word}` is in this group twice")) });
                }
                Some(_) if items.len() == MAX_PLACED => {
                    problems.push(Problem {
                        line,
                        message: Said::AsSent(format!("only the first {MAX_PLACED} of this group are shown")),
                    });
                    break;
                }
                Some(entry) => items.push(entry),
            }
        }
        let (icon, tint) = self.read_look(problems);
        Ok(Does::Group { items, icon, tint })
    }

    /// Icon and tint for a snippet or group: one that can't be used never costs
    /// the action.
    fn read_look(&self, problems: &mut Vec<Problem>) -> (ChosenIcon, Tint) {
        let icon = self.word("icon", chosen_icon).unwrap_or_else(|p| {
            problems.push(p);
            None
        });
        let tint = self.word("tint", Tint::parse).unwrap_or_else(|p| {
            problems.push(p);
            None
        });
        (icon.unwrap_or(ChosenIcon::Glyph(Glyph::Bolt)), tint.unwrap_or(Tint::Lime))
    }

    fn agent(&self) -> Result<Does, Problem> {
        let agent = self.needed_word("agent", |id| match id {
            "favourite" => Some(Agent::Favourite),
            id => catalog::is_name(id).then(|| Agent::Entry(id.into())),
        })?;
        Ok(Does::Agent { agent, opens: self.word("in_pane", Opens::parse)?.unwrap_or(Opens::NewTab) })
    }

    fn machines(&self) -> Result<Machines, Problem> {
        let Some(item) = self.table.get("machines") else { return Ok(Machines::Every) };
        let names = item.as_array().and_then(|a| a.iter().map(|v| v.as_str().map(str::to_string)).collect());
        match names {
            None => Err(self.problem("machines", "`machines` is a list of machines' names, each in quotes".into())),
            Some(names) if Vec::is_empty(&names) => {
                Err(self.problem("machines", "with no machine in `machines` it would never show".into()))
            }
            Some(names) => Ok(Machines::Only(names)),
        }
    }

    /// The value of `key`, as text: an error when it has none.
    fn needed(&self, key: &str) -> Result<&str, Problem> {
        self.text_of(key)?.ok_or_else(|| self.problem(key, format!("this quick action has no `{key}`")))
    }

    /// The value of `key`, as text.
    fn text_of(&self, key: &str) -> Result<Option<&str>, Problem> {
        let Some(item) = self.table.get(key) else { return Ok(None) };
        let text = item.as_str();
        text.map(Some).ok_or_else(|| self.problem(key, format!("a quick action's `{key}` is text in quotes")))
    }

    /// What the value of `key` stands for, as `meant` has it: an error when
    /// that is nothing.
    fn word<T>(&self, key: &str, meant: impl Fn(&str) -> Option<T>) -> Result<Option<T>, Problem> {
        let Some(word) = self.text_of(key)? else { return Ok(None) };
        let unknown = || self.problem(key, format!("`{word}` can't be a quick action's `{key}`"));
        meant(word).map(Some).ok_or_else(unknown)
    }

    fn needed_word<T>(&self, key: &str, meant: impl Fn(&str) -> Option<T>) -> Result<T, Problem> {
        self.needed(key)?;
        self.word(key, meant)?.ok_or_else(|| self.problem(key, format!("this quick action has no `{key}`")))
    }

    /// `message`, at the line of `key`, else of the entry's header.
    fn problem(&self, key: &str, message: String) -> Problem {
        let at = self.table.key(key).and_then(|k| k.span()).or(self.table.span()).unwrap_or_default();
        Problem { line: Some(line_at(self.text, at.start)), message: Said::AsSent(message) }
    }

    fn place(&self, known_by_id: bool, table_index: usize) -> EntryAt {
        let mut spans = Vec::new();
        collect_table_spans(self.table, &mut spans);
        let values = self.table.iter().filter_map(|(key, item)| Some((key.to_string(), item.span()?))).collect();
        EntryAt { header: self.table.span().unwrap_or_default(), table_index, spans, known_by_id, values }
    }
}

/// The icon `word` names: one of the app's by its word, else a file.
fn chosen_icon(word: &str) -> Option<ChosenIcon> {
    let file = || is_icon_file(word).then(|| ChosenIcon::File(word.into()));
    Glyph::parse(word).map(ChosenIcon::Glyph).or_else(file)
}

/// `slug`, `owner/name`, as repositories are compared.
pub(super) fn repository(slug: &str) -> Option<String> {
    let url = crate::panel::package::canonical_repository(&format!("{REPOSITORIES}{slug}"))?;
    url.strip_prefix(REPOSITORIES).map(str::to_string)
}

/// `text`, which the app is to change, read; an error says to fix it first.
pub(super) fn parse_to_edit(text: &str) -> Result<Parsed, String> {
    parse(text, &Surfaces::default()).map_err(|p| format!("{}; fix it by hand first", problem_of(FILE, p)))
}

/// Remove unknown, self-referential, or nested-group entries from every
/// `Does::Group`, reporting each with the line of its `items` key.
fn validate_groups(text: &str, parsed: &mut Parsed, unusable: &HashSet<String>) {
    let known: HashSet<String> = parsed.actions.iter().map(|a| a.handle.clone()).collect();
    let groups: HashSet<String> =
        parsed.actions.iter().filter(|a| a.definition.does.is_group()).map(|a| a.handle.clone()).collect();
    let sets = GroupCheck { known: &known, groups: &groups, unusable };
    for (i, action) in parsed.actions.iter_mut().enumerate() {
        let handle = action.handle.clone();
        let line = parsed.places[i].values.get("items").map(|s| line_at(text, s.start));
        let Does::Group { items, .. } = &mut action.definition.does else { continue };
        *items = filter_group_items(items.drain(..), &handle, line, &sets, &mut parsed.problems);
        if !parsed.places[i].known_by_id {
            action.handle = handle_of(&action.definition);
        }
    }
}

struct GroupCheck<'a> {
    known: &'a HashSet<String>,
    groups: &'a HashSet<String>,
    unusable: &'a HashSet<String>,
}

fn filter_group_items(
    entries: impl Iterator<Item = Placed>,
    handle: &str,
    line: Option<usize>,
    sets: &GroupCheck<'_>,
    problems: &mut Vec<Problem>,
) -> Vec<Placed> {
    let mut kept = Vec::new();
    for entry in entries {
        if let Placed::Action(id) = &entry {
            if let Some(message) = invalid_group_member(id, handle, sets) {
                problems.push(Problem { line, message: Said::AsSent(message) });
                continue;
            }
            if sets.unusable.contains(id) {
                continue;
            }
        }
        kept.push(entry);
    }
    kept
}

fn invalid_group_member(id: &str, handle: &str, sets: &GroupCheck<'_>) -> Option<String> {
    if id == handle {
        Some("a quick action group can't contain itself".into())
    } else if sets.groups.contains(id) {
        Some(format!("`{id}` is a group: groups can't contain other groups"))
    } else if !sets.known.contains(id) && !sets.unusable.contains(id) {
        Some(format!("there's no quick action with the id `{id}`"))
    } else {
        None
    }
}
