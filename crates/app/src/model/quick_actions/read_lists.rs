//! `[surfaces]` read: what each surface shows. An entry that can't be drawn
//! is reported and left out; a list that isn't one leaves its surface as it
//! was.

use super::{Action, Does, MAX_PLACED, Placed, Surface, Surfaces};
use crate::language::Said;
use crate::model::Problem;
use crate::model::toml_text::line_at;
use std::collections::HashSet;
use toml_edit::{Array, Item};

/// The table each list is in, under `surfaces` for a sidebar row's.
pub(super) const SIDEBAR: &str = "sidebar";
const DETECTED_AGENTS: &str = "show_detected_agents";

/// What an entry may name.
pub(super) struct Known<'a> {
    /// The actions read.
    pub actions: &'a [Action],
    /// The ids of those that couldn't be: reported already.
    pub unusable: &'a HashSet<String>,
}

/// The item under `surfaces` that holds the list of `surface`.
pub(super) fn list_item(surfaces: &Item, surface: Surface) -> Option<&Item> {
    let table = if surface.is_row() { surfaces.get(SIDEBAR)? } else { surfaces };
    table.get(surface.key())
}

/// What `surfaces` says each surface shows, over `last`, and what's wrong in
/// it.
pub(super) fn read(text: &str, surfaces: Option<&Item>, known: &Known, last: &Surfaces) -> (Surfaces, Vec<Problem>) {
    let mut read = Surfaces::default();
    let mut problems = Vec::new();
    let Some(surfaces) = surfaces else { return (read, problems) };
    let not_a_table =
        |item: &Item, name: &str| (!item.is_table_like()).then(|| wrong(text, item, format!("`{name}` is a table")));
    let sidebar = surfaces.get(SIDEBAR).and_then(|s| not_a_table(s, "surfaces.sidebar"));
    if let Some(problem) = not_a_table(surfaces, "surfaces").or(sidebar) {
        return (last.clone(), vec![problem]);
    }
    for surface in Surface::ALL {
        let Some(item) = list_item(surfaces, surface) else { continue };
        let list = match item.as_array().filter(|a| a.iter().all(|v| v.is_str())) {
            Some(array) => drawn(text, surface, array, known, &mut problems),
            None => {
                problems.push(wrong(
                    text,
                    item,
                    format!("`{}` is a list of quick actions, each in quotes", surface.key()),
                ));
                last.list(surface).to_vec()
            }
        };
        read.set(surface, list);
    }
    if let Some(item) = surfaces.get(DETECTED_AGENTS) {
        read.show_detected_agents = item.as_bool().unwrap_or_else(|| {
            problems.push(wrong(text, item, format!("`{DETECTED_AGENTS}` is true or false")));
            last.show_detected_agents
        });
    }
    (read, problems)
}

/// What of `array` is drawn on `surface`, saying in `problems` what isn't.
fn drawn(text: &str, surface: Surface, array: &Array, known: &Known, problems: &mut Vec<Problem>) -> Vec<Placed> {
    let mut list = Vec::new();
    for value in array {
        let word = value.as_str().unwrap_or_default();
        let line = value.span().map(|s| line_at(text, s.start));
        let mut report = |message: String| problems.push(Problem { line, message: Said::AsSent(message) });
        match placed(word, known) {
            Err(why) => report(why),
            Ok(None) => {}
            Ok(Some(entry)) if list.contains(&entry) => report(format!("`{word}` is in this list twice")),
            Ok(Some(_)) if list.len() == MAX_PLACED => {
                report(format!("only the first {MAX_PLACED} of this list are shown"));
                break;
            }
            Ok(Some(entry)) => {
                if surface.is_row() && needs_pane(&entry, known) {
                    report(format!("`{word}` works in a terminal's pane only, so it can't run from the sidebar"));
                }
                list.push(entry);
            }
        }
    }
    list
}

/// What `word` names; `None` for an action that couldn't be read, which is
/// reported where it is.
fn placed(word: &str, known: &Known) -> Result<Option<Placed>, String> {
    match Placed::parse(word) {
        Some(Placed::Action(id)) if !known.actions.iter().any(|a| a.handle == id) => {
            let reported = known.unusable.contains(&id);
            if reported { Ok(None) } else { Err(format!("there's no quick action with the id `{id}`")) }
        }
        None => Err(format!("this version has no quick action `{word}`")),
        found => Ok(found),
    }
}

fn needs_pane(entry: &Placed, known: &Known) -> bool {
    match entry {
        Placed::Action(id) => known.actions.iter().any(|a| a.handle == *id && a.definition.does.needs_pane()),
        Placed::Builtin(builtin) => Does::Builtin(*builtin).needs_pane(),
        Placed::Panel(panel) => Does::Panel(*panel).needs_pane(),
        Placed::FavouriteAgent | Placed::Agent(_) | Placed::Snippet(_) | Placed::Extension(_) => false,
    }
}

fn wrong(text: &str, item: &Item, message: String) -> Problem {
    Problem { line: item.span().map(|s| line_at(text, s.start)), message: Said::AsSent(message) }
}
