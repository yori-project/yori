//! A change to the snippets, made as an edit of the file's own text: only
//! what the change is about is written, at the parser's own positions, so
//! comments, fields this version doesn't know and line ends stay byte for
//! byte. The result is read again, and refused unless it says exactly what
//! was meant.

use super::parse::{EntryAt, Parsed, parse};
use super::{Change, FILE, Snippet, Targeting, Text, same_name};
use crate::language::messages::{config, snippets as says};
use crate::language::{Said, Theirs};
use std::ops::Range;

/// A piece of the text and what goes there instead.
type Splice = (Range<usize>, String);

/// `text` with `change` made, an entry that needs an id given `id`; an error
/// says why nothing was changed.
pub fn apply(text: &str, change: &Change, id: &str) -> Result<String, Said> {
    let parsed = parse(text).map_err(|p| config::fix_first(p.of(FILE)))?;
    let (meant, splices) = planned(text, &parsed, change, id)?;
    let new = spliced(text, splices);
    match parse(&new) {
        Ok(read) if read.snippets == meant => Ok(new),
        _ => Err(says::not_in_place(Theirs::path(FILE)).into()),
    }
}

/// What the file should say once `change` is made, and the splices that make
/// it.
fn planned(text: &str, parsed: &Parsed, change: &Change, id: &str) -> Result<(Vec<Snippet>, Vec<Splice>), Said> {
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
    let Text { name, command, targeting } = text.clone();
    Snippet { handle: handle.into(), name, command, targeting }
}

/// Where `from` is now, if the file still says it as the person saw it.
fn find(parsed: &Parsed, from: &Snippet) -> Result<usize, Said> {
    let (name, file) = (Theirs::name(&from.name), Theirs::path(FILE));
    let mut known = parsed.snippets.iter().enumerate().filter(|(_, s)| s.handle == from.handle);
    let Some((i, now)) = known.next() else { return Err(says::gone(name, file).into()) };
    if known.next().is_some() {
        return Err(says::twice(file, name).into());
    }
    if now != from {
        return Err(says::changed(name, file).into());
    }
    Ok(i)
}

/// Refuse a name another entry than `own` has, letter case aside. An entry
/// whose name stays may keep one the file gave to two.
fn check_name_free(snippets: &[Snippet], to: &Text, own: Option<usize>) -> Result<(), Said> {
    if own.is_some_and(|i| same_name(&snippets[i].name, &to.name)) {
        return Ok(());
    }
    match snippets.iter().find(|s| same_name(&s.name, &to.name)) {
        Some(other) => Err(says::name_taken(Theirs::name(&other.name)).into()),
        None => Ok(()),
    }
}

/// The values of the entry `at` that change as it goes from `from` to `to`,
/// with an id where it has none that can be used. What it didn't have goes
/// in right under its header, as one piece.
fn changed_values(text: &str, at: &EntryAt, from: &Snippet, to: &Text, id: &str) -> Vec<Splice> {
    let mut splices = Vec::new();
    let mut added = Vec::new();
    if from.name != to.name {
        splices.push((at.name.clone(), quoted(&to.name)));
    }
    if from.command != to.command {
        splices.push((at.command.clone(), quoted(&to.command)));
    }
    match &at.id {
        _ if at.known_by_id => {}
        Some(unusable) => splices.push((unusable.clone(), quoted(id))),
        None => added.push(format!("id = {}", quoted(id))),
    }
    changed_targeting(text, at, (&from.targeting, &to.targeting), (&mut splices, &mut added));
    if !added.is_empty() {
        let under = line_end(text, at.header.end);
        let lines = added.iter().map(|line| format!("{line}{}", line_break(text))).collect();
        splices.push((under..under, lines));
    }
    splices
}

/// What changes in where the entry `at` runs, `from` one `to` another: values
/// replaced and lines taken out in `splices`, and new lines in `added`.
fn changed_targeting(
    text: &str,
    at: &EntryAt,
    (from, to): (&Targeting, &Targeting),
    (splices, added): (&mut Vec<Splice>, &mut Vec<String>),
) {
    if from == to {
        return;
    }
    let places = [&at.targeting.machine, &at.targeting.target, &at.targeting.new_tab];
    for (((key, was), (_, is)), place) in written(from).into_iter().zip(written(to)).zip(places) {
        match (place, is) {
            (Some(_), is) if is == was => {}
            (Some(at), Some(value)) => splices.push((at.clone(), value)),
            (Some(at), None) => splices.push((line_start(text, at.start)..line_end(text, at.end), String::new())),
            (None, Some(value)) => added.push(format!("{key} = {value}")),
            (None, None) => {}
        }
    }
}

/// The keys that say `targeting`, each with its value, or none where it is
/// the default and left out.
fn written(targeting: &Targeting) -> [(&'static str, Option<String>); 3] {
    [
        ("machine", targeting.machine().map(quoted)),
        ("target", targeting.target().name().map(quoted)),
        ("new_tab", targeting.new_tab().then(|| "true".to_string())),
    ]
}

/// A new entry, to go at the end of `text`, a blank line after what's there.
fn new_entry(text: &str, to: &Text, id: &str) -> String {
    let end = line_break(text);
    let before = match text {
        "" => String::new(),
        t if t.ends_with('\n') => end.to_string(),
        _ => end.repeat(2),
    };
    let (id, name, command) = (quoted(id), quoted(&to.name), quoted(&to.command));
    let targeting: String = written(&to.targeting)
        .into_iter()
        .filter_map(|(key, value)| Some(format!("{key} = {}{end}", value?)))
        .collect();
    format!("{before}[[snippet]]{end}id = {id}{end}name = {name}{end}command = {command}{end}{targeting}")
}

/// The lines of the entry `at`: the comment lines right above it, its own,
/// and one blank line after it where one is before it too. An error where
/// something else is written between them.
fn whole_entry(text: &str, parsed: &Parsed, at: &EntryAt) -> Result<Range<usize>, Said> {
    let end = at.spans.iter().map(|s| s.end).max().unwrap_or(at.header.end);
    let lines = line_start(text, at.header.start)..line_end(text, end);
    let within = |s: &&Range<usize>| lines.contains(&s.start);
    if parsed.spans.iter().filter(within).count() != at.spans.len() {
        return Err(says::in_the_middle(Theirs::path(FILE)).into());
    }
    // What is written above ends here: a line of it isn't a comment,
    // whatever it starts with.
    let above = parsed.spans.iter().filter(|s| s.end <= lines.start).map(|s| s.end).max().unwrap_or(0);
    let start = comments_start(text, lines.start, above);
    let blank = |line: &str| line.trim().is_empty();
    let after = line_end(text, lines.end);
    let blank_before = start == 0 || blank(&text[line_start(text, start - 1)..start]);
    let end = if blank_before && blank(&text[lines.end..after]) { after } else { lines.end };
    Ok(start..end)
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

/// `text` as a TOML string.
fn quoted(text: &str) -> String {
    toml_edit::Value::from(text).to_string()
}

/// How `text` ends its lines.
fn line_break(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// Just past the end of the line `at` is on, its line break included.
fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i + 1)
}

/// `text` with each splice made; none overlaps another.
fn spliced(text: &str, mut splices: Vec<Splice>) -> String {
    splices.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
    let mut new = text.to_string();
    for (at, with) in splices {
        new.replace_range(at, &with);
    }
    new
}
