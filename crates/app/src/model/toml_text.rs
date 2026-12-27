//! A person's TOML file edited as text: where the parser says each thing is,
//! and pieces replaced there, so everything else (comments, keys this
//! version doesn't know, line ends) stays byte for byte. Printing the parsed
//! document again would change a file with CRLF line ends.

use super::Problem;
use std::cmp::Reverse;
use std::ops::Range;
use toml_edit::{Document, Item, Table};

/// What a refusal the app can't work round ends with.
pub(super) const BY_HAND: &str = "change it in the file by hand";

/// A piece of the text and what goes there instead.
pub(super) type Splice = (Range<usize>, String);

/// `text` parsed, each thing in it with its place; the first mistake when it
/// isn't TOML.
pub(super) fn document(text: &str) -> Result<Document<&str>, Problem> {
    Document::parse(text).map_err(|e| Problem {
        line: e.span().map(|s| line_at(text, s.start)),
        message: crate::language::Said::AsSent(e.message().trim().to_string()),
    })
}

/// Format `problem` in `file` as English text for config error messages.
pub(super) fn problem_of(file: &str, problem: Problem) -> String {
    crate::language::Languages::english(&problem.of(file))
}

/// `text` with each splice made; none overlaps another. Of several put in at
/// one place, the first given ends up last.
pub(super) fn spliced(text: &str, mut splices: Vec<Splice>) -> String {
    // From the end, so a place found in `text` still holds. At one place,
    // what is taken out goes before anything is put in.
    splices.sort_by_key(|(at, _)| (Reverse(at.start), Reverse(at.end)));
    let mut new = text.to_string();
    for (at, with) in splices {
        new.replace_range(at, &with);
    }
    new
}

/// The lines of the table whose header is at `header` and whose parts are at
/// `own`: the comment lines right above it, its own, and one blank line after
/// it where one is before it too. `None` where something else of the file,
/// whose parts are at `all`, is written between them.
pub(super) fn whole_table(
    text: &str,
    header: &Range<usize>,
    own: &[Range<usize>],
    all: &[Range<usize>],
) -> Option<Range<usize>> {
    let end = own.iter().map(|s| s.end).max().unwrap_or(header.end);
    let lines = line_start(text, header.start)..line_end(text, end);
    if all.iter().filter(|s| lines.contains(&s.start)).count() != own.len() {
        return None;
    }
    // What is written above ends here: a line of it isn't a comment,
    // whatever it starts with.
    let above = all.iter().filter(|s| s.end <= lines.start).map(|s| s.end).max().unwrap_or(0);
    let start = comments_start(text, lines.start, above);
    let blank = |line: &str| line.trim().is_empty();
    let after = line_end(text, lines.end);
    let blank_before = start == 0 || blank(&text[line_start(text, start - 1)..start]);
    let end = if blank_before && blank(&text[lines.end..after]) { after } else { lines.end };
    Some(start..end)
}

/// Where the comment lines right above the line at `from` start, going no
/// further up than `above`.
fn comments_start(text: &str, from: usize, above: usize) -> usize {
    let mut start = from;
    while start > above {
        let line = line_start(text, start - 1);
        if line < above || !text[line..start].trim_start().starts_with('#') {
            break;
        }
        start = line;
    }
    start
}

/// What goes between `text` and a table put after it: a blank line.
pub(super) fn gap_after(text: &str) -> String {
    match text {
        "" => String::new(),
        t if t.ends_with('\n') => line_break(t).to_string(),
        t => line_break(t).repeat(2),
    }
}

/// `text` as a TOML string.
pub(super) fn quoted(text: &str) -> String {
    toml_edit::Value::from(text).to_string()
}

/// How `text` ends its lines.
pub(super) fn line_break(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Where the line `at` is on starts.
pub(super) fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// Just past the end of the line `at` is on, its line break included.
pub(super) fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i + 1)
}

/// The 1-based line `at` is on in `text`.
pub(super) fn line_at(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|b| **b == b'\n').count() + 1
}

/// Where each header and value under `item` is.
pub(super) fn collect_spans(item: &Item, spans: &mut Vec<Range<usize>>) {
    match item {
        Item::None => {}
        Item::Value(value) => spans.extend(value.span()),
        Item::Table(table) => collect_table_spans(table, spans),
        Item::ArrayOfTables(tables) => tables.iter().for_each(|t| collect_table_spans(t, spans)),
    }
}

/// Where `table`'s header is, and each header and value it holds.
pub(super) fn collect_table_spans(table: &Table, spans: &mut Vec<Range<usize>>) {
    spans.extend(table.span());
    table.iter().for_each(|(_, item)| collect_spans(item, spans));
}
