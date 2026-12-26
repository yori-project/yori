//! What `state` says of the highlighting in a changes view's diff
//! (scenarios.md, "App people"), so a scenario checks each line's colours by
//! role, without pixels.

use super::{Column, FileSyntax, Highlight};
use crate::language::Languages;
use crate::model::changes::{Cell, Row, View};
use serde_json::{Value, json};
use yori_client::git::diff::LineKind;

/// The most lines `state` lists, from the first row in view: a diff may
/// be a mebibyte, and a state is asked for many times a second.
pub const LINES_LISTED: usize = 200;

/// `changes.highlight`: how far the highlighting of the file shown is
/// (`plain`, `reading`, `highlighted`), and what its header says of sides
/// that aren't highlighted.
pub fn highlight_json(view: &View, languages: &Languages) -> Value {
    let syntax = view.file_syntax();
    let notes: Vec<String> =
        syntax.iter().flat_map(|s| s.notes()).map(|note| languages.show(&note).text().to_string()).collect();
    json!({
        "state": syntax.map_or(Highlight::Plain, |s| s.state()).word(),
        "notes": notes,
    })
}

/// `changes.lines`: the diff's lines from the first row in view, at most
/// [`LINES_LISTED`], each with its `kind`, its numbers, its `text` and
/// its `roles`: each highlighted run and its role, in order, or null for
/// a line that isn't highlighted. Side by side, an unchanged line is
/// listed once, as its left column is drawn.
pub fn lines_json(view: &View, rows: &[Row]) -> Value {
    let syntax = view.file_syntax();
    let cells = rows.iter().skip(view.scroll).flat_map(|row| match row {
        Row::Line(cell) => vec![cell],
        Row::Pair(old, new) => {
            old.iter().chain(new.iter().filter(|c| c.kind != LineKind::Context || old.is_none())).collect()
        }
        _ => Vec::new(),
    });
    cells.take(LINES_LISTED).map(|cell| line_json(cell, syntax)).collect()
}

fn line_json(cell: &Cell, syntax: Option<FileSyntax<'_>>) -> Value {
    let roles = syntax.and_then(|s| s.line(cell, Column::Old)).map(|spans| {
        let runs = spans.iter().filter_map(|s| Some(json!([cell.text.get(s.start..s.end)?, s.role.key()])));
        runs.collect::<Vec<Value>>()
    });
    json!({
        "kind": match cell.kind {
            LineKind::Context => "context",
            LineKind::Removed => "removed",
            LineKind::Added => "added",
        },
        "old": cell.old,
        "new": cell.new,
        "text": cell.text,
        "roles": roles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cell(kind: LineKind, text: &str) -> Cell {
        Cell { kind, old: Some(1), new: Some(1), text: text.into(), words: Vec::new() }
    }

    #[test]
    fn lines_are_listed_from_the_first_row_in_view_an_unchanged_pair_once_and_plain_as_null() {
        let mut view = crate::model::changes::View::new(
            crate::model::machines::MachineId::new("aaaa"),
            "studio".into(),
            "/home/me/api".into(),
            crate::model::layout::TabId(9),
            None,
        );
        let same = cell(LineKind::Context, "fn one() {}");
        let rows = vec![
            Row::Hunk { index: 0, header: "@@ −1,2 +1,2 @@".into() },
            Row::Pair(Some(same.clone()), Some(same)),
            Row::Pair(Some(cell(LineKind::Removed, "old")), Some(cell(LineKind::Added, "new"))),
            Row::Pair(None, Some(cell(LineKind::Added, "more"))),
        ];
        let listed = lines_json(&view, &rows);
        let texts: Vec<&str> = listed.as_array().unwrap().iter().map(|l| l["text"].as_str().unwrap()).collect();
        assert_eq!(texts, ["fn one() {}", "old", "new", "more"]);
        assert_eq!(listed[1], json!({"kind": "removed", "old": 1, "new": 1, "text": "old", "roles": null}));
        assert_eq!(highlight_json(&view, &Languages::default()), json!({"state": "plain", "notes": []}));
        view.scroll = 3;
        assert_eq!(lines_json(&view, &rows).as_array().unwrap().len(), 1);
    }
}
