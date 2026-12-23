//! Changing one setting as an edit of the person's own `settings.toml` text.

use super::Settings;
use crate::language::Theirs;
use crate::language::messages::config;
use crate::model::Problem;

/// `text` (the person's `settings.toml`) with `key` set to `value`: its
/// line replaced, or added after the others; and when `value` is the
/// default, the line taken out, so the file holds only what differs and
/// a changed default reaches them (`agent = ""`, the most used, is its
/// default too). Everything else (comments, other
/// lines, settings this version doesn't know) is kept as it is. Refused,
/// with what's wrong, when `text` isn't TOML (it is never written over)
/// or `value` isn't one `key` can have.
pub fn edit(text: &str, key: &str, value: &toml::Value) -> Result<String, Problem> {
    let before: toml::Table = text.parse().map_err(|e| Problem::from_toml(text, &e))?;
    let mut set = Settings::default();
    set.set(key, value).map_err(|message| Problem { line: None, message })?;
    let is_default = set == Settings::default();
    let (out, at) = edited(text, key, value, is_default);
    // Only `key` changed, or the edit is refused (a value over several
    // lines, say, which a line can't replace).
    let refused = || Problem { line: at.map(|i| i + 1), message: config::not_in_place(Theirs::code(key)).into() };
    let after: toml::Table = out.parse().map_err(|_| refused())?;
    let mut expected = before;
    if is_default {
        expected.remove(key);
    } else {
        expected.insert(key.to_string(), value.clone());
    }
    if after != expected {
        return Err(refused());
    }
    Ok(out)
}

/// `text` with `key`'s line set to `value`, or taken out when `value` is
/// the default; and which line `key` was on, if it was.
fn edited(text: &str, key: &str, value: &toml::Value, is_default: bool) -> (String, Option<usize>) {
    // The file's own line endings: CRLF if it uses them.
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<&str> = text.lines().collect();
    // Top-level keys only: those before the first table header.
    let top = lines.iter().position(|l| l.trim_start().starts_with('[')).unwrap_or(lines.len());
    let at = lines[..top].iter().position(|l| sets(l, key));
    let new = match at {
        Some(i) => set_in(lines[i], key, value),
        None => format!("{key} = {value}"),
    };
    put_line(&mut lines, at, top, is_default, &new);
    let mut out = lines.join(eol);
    if !out.is_empty() {
        out.push_str(eol);
    }
    (out, at)
}

/// `line`, which sets `key`, setting it to `value`: the line's own indent
/// and comment stay.
fn set_in(line: &str, key: &str, value: &toml::Value) -> String {
    let indent = &line[..line.len() - line.trim_start().len()];
    // From the space before its `#`.
    let comment = comment_of(line).map_or("", |c| &line[line[..c].trim_end().len()..]);
    format!("{indent}{key} = {value}{comment}")
}

/// Put `new` in place of the line at `at`, or take that line out when the
/// value is the default; with no line yet, add `new` among the top-level
/// keys (those before line `top`), unless it is the default.
fn put_line<'a>(lines: &mut Vec<&'a str>, at: Option<usize>, top: usize, is_default: bool, new: &'a str) {
    match (at, is_default) {
        (Some(i), true) => {
            lines.remove(i);
        }
        (Some(i), false) => lines[i] = new,
        (None, true) => {}
        (None, false) => {
            // After the last line that says anything, above any table.
            let end = lines[..top].iter().rposition(|l| !l.trim().is_empty()).map_or(0, |i| i + 1);
            lines.insert(end, new);
        }
    }
}

/// Where `line`'s comment starts (its `#`), outside any string.
pub(super) fn comment_of(line: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match quote {
            Some(q) => (quote, escaped) = in_string(q, escaped, c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' => return Some(i),
            None => {}
        }
    }
    None
}

/// Inside a string opened by quote `q`, after `escaped` (a `\` just
/// before, in a `"` string), `c`: the quote still open, if it is, and
/// whether the next character is escaped.
fn in_string(q: char, escaped: bool, c: char) -> (Option<char>, bool) {
    match q {
        '"' if escaped => (Some(q), false),
        '"' if c == '\\' => (Some(q), true),
        _ if c == q => (None, escaped),
        _ => (Some(q), escaped),
    }
}

/// Whether `line` sets `key` (`key =`, `"key" =`, `'key' =`).
fn sets(line: &str, key: &str) -> bool {
    let line = line.trim_start();
    let rest = line
        .strip_prefix(&format!("\"{key}\""))
        .or_else(|| line.strip_prefix(&format!("'{key}'")))
        .or_else(|| line.strip_prefix(key));
    rest.is_some_and(|r| r.trim_start().starts_with('='))
}
