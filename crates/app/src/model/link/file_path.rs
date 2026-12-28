//! File-path extraction and OSC 8 `file://` parsing for terminal panes:
//! detects clickable file paths (with optional `:line`, `:line:col`,
//! `:line-end_line`, or `(line,col)` suffixes) across soft-wrapped rows.

use super::Link;
use super::logical_line::LogicalLine;
use crate::model::layout::PaneId;
use crate::model::render::RowView;
use std::path::Path;
use std::sync::Arc;

const FILE_SCHEME: &str = "file:";

/// A parsed file path and optional source location extracted from a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePathHit {
    /// Original matched token or URL for user-facing error notices.
    pub raw: String,
    /// Extracted file path (absolute, `~/…`, or relative).
    pub path: String,
    /// The place in it.
    pub at: FileLocation,
}

/// A place in a file, as far as what was printed says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileLocation {
    /// 1-based start line number, if present.
    pub line: Option<u32>,
    /// 1-based inclusive end line number, if a range was given.
    pub end_line: Option<u32>,
    /// 1-based column number, if present.
    pub column: Option<u32>,
}

/// Parse an OSC 8 `file://` URL (e.g. `file:///a/b.rs#L42` or
/// `file://host/a/b.rs:10:3`). One naming a host other than `localhost` and
/// the terminal's own (`own_hosts`) is a file somewhere else, which the
/// terminal's machine can't be asked for.
pub fn parse_file_url(url: &str, own_hosts: &[String]) -> Option<FilePathHit> {
    let (encoded, fragment) = own_path_and_fragment(url, own_hosts)?;
    let decoded = percent_decode(encoded);
    let (path, mut at) = split_location(&decoded);
    if at.line.is_none() {
        at = fragment.and_then(parse_fragment_loc).unwrap_or(at);
    }
    if path.is_empty() || path == "/" {
        return None;
    }
    Some(FilePathHit { raw: url.to_string(), path: path.to_string(), at })
}

/// The path, still encoded, and the fragment of a `file://` URL naming a file
/// of a machine that `own_hosts` names.
fn own_path_and_fragment<'a>(url: &'a str, own_hosts: &[String]) -> Option<(&'a str, Option<&'a str>)> {
    let rest = url.get(FILE_SCHEME.len()..).filter(|_| is_file_url(url))?.strip_prefix("//")?;
    let (body, fragment) = match rest.split_once('#') {
        Some((body, fragment)) => (body, Some(fragment)),
        None => (rest, None),
    };
    let (host, path) = body.split_at(body.find('/')?);
    is_own_host(host, own_hosts).then_some((path, fragment))
}

/// Whether `url` names a file, on whatever machine, in any spelling of the
/// scheme.
pub fn is_file_url(url: &str) -> bool {
    url.get(..FILE_SCHEME.len()).is_some_and(|scheme| scheme.eq_ignore_ascii_case(FILE_SCHEME))
}

/// Parse a plain-text terminal token into a [`FilePathHit`] if it looks like a
/// real file path rather than a URL, CLI flag, or ordinary prose word.
pub fn parse_file_token(token: &str) -> Option<FilePathHit> {
    let cleaned = trim_token(token);
    if cleaned.len() < 2 || is_non_file_token(cleaned) {
        return None;
    }
    let (path, at) = split_location(cleaned);
    if !looks_like_file_path(path) {
        return None;
    }
    Some(FilePathHit { raw: cleaned.to_string(), path: path.to_string(), at })
}

/// Find a clickable plain-text file path under cell `at = (col, row)` of the
/// drawn `rows`, joining rows the terminal soft-wrapped.
pub fn file_path_at(pane: PaneId, at: (u16, u16), rows: &[Arc<RowView>]) -> Option<Link> {
    let line = LogicalLine::around(rows, at)?;
    let word = line.word()?;
    let trimmed = trim_token(&line.text[word.clone()]);
    let hit = parse_file_token(trimmed)?;
    let start = word.start + line.text[word].find(trimmed)?;
    let spans = line.spans(start..start + trimmed.len());
    Some(Link { pane, target: hit.raw.clone(), spans, file_path: Some(hit) })
}

/// Whether a `file://` URL's `host` is the machine its terminal runs on: a
/// host name with or without its domain, in any case.
fn is_own_host(host: &str, own_hosts: &[String]) -> bool {
    let first_label = |name: &str| name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    host.is_empty()
        || host.eq_ignore_ascii_case("localhost")
        || own_hosts.iter().any(|own| first_label(own) == first_label(host))
}

/// Build ordered daemon candidate paths for a clicked terminal file path:
/// absolute paths as-is, `~/…` as daemon home-relative, and relative paths
/// resolved against terminal `cwd` first with one `session_folder` fallback.
pub fn resolve_candidates(hit_path: &str, cwd: Option<&str>, session_folder: Option<&str>) -> Vec<String> {
    if hit_path.starts_with('/') {
        return vec![hit_path.to_string()];
    }
    if let Some(rest) = hit_path.strip_prefix("~/") {
        return vec![rest.to_string()];
    }
    let clean = hit_path.strip_prefix("./").unwrap_or(hit_path);
    let mut out = Vec::new();
    for base in [cwd, session_folder].into_iter().flatten() {
        if base.is_empty() {
            continue;
        }
        let joined = normalize_join(base, clean);
        if !out.contains(&joined) {
            out.push(joined);
        }
    }
    if out.is_empty() {
        out.push(clean.to_string());
    }
    out
}

/// `rel` from the folder `base`, its `.` and `..` worked out.
pub(in crate::model) fn normalize_join(base: &str, rel: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let abs = base.starts_with('/');
    for seg in base.split('/').chain(rel.split('/')) {
        match seg {
            "" | "." => {}
            ".." => {
                if !parts.is_empty() && parts.last().map(String::as_str) != Some("..") {
                    parts.pop();
                } else if !abs {
                    parts.push("..".to_string());
                }
            }
            s => parts.push(s.to_string()),
        }
    }
    if abs { format!("/{}", parts.join("/")) } else { parts.join("/") }
}

fn trim_token(raw: &str) -> &str {
    let mut s = raw.trim_start_matches(['"', '\'', '`', '(', '[', '{', '<']);
    loop {
        let next = without_end_punctuation(s.trim_end_matches(['"', '\'', '`', ',', ';', '!', '?']));
        if next.len() == s.len() {
            return s;
        }
        s = next;
    }
}

/// `s` without the last character, if that ends the words around the path: a
/// colon, a full stop, or a bracket that wasn't opened in it.
fn without_end_punctuation(s: &str) -> &str {
    const BRACKETS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')];
    let unopened = BRACKETS.iter().any(|(open, close)| s.ends_with(*close) && !s.contains(*open));
    let stop = s.ends_with(':') || (s.ends_with('.') && !s.ends_with(".."));
    if unopened || stop { &s[..s.len() - 1] } else { s }
}

fn is_non_file_token(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    ["http://", "https://", "mailto:", "ws://", "wss://", "ftp://", "ssh://", "git@"]
        .iter()
        .any(|p| lower.starts_with(p))
        || s.starts_with("--")
        || s.contains('\0')
}

/// The path `s` starts with and the place in it that its end names, in any of
/// the ways programs print one.
fn split_location(s: &str) -> (&str, FileLocation) {
    split_paren_loc(s).or_else(|| split_colon_loc(s)).unwrap_or((s, FileLocation::default()))
}

/// `path(line)` or `path(line,column)`.
fn split_paren_loc(s: &str) -> Option<(&str, FileLocation)> {
    let (path, inside) = s.strip_suffix(')')?.rsplit_once('(').filter(|(path, _)| !path.is_empty())?;
    let at = match inside.split_once(',') {
        Some((line, column)) => line_and_column(line.trim(), column.trim())?,
        None => one_line(inside.trim())?,
    };
    Some((path, at))
}

/// `path:line:column`, `path:line-end_line` or `path:line`.
fn split_colon_loc(s: &str) -> Option<(&str, FileLocation)> {
    let (head, tail) = s.rsplit_once(':').filter(|(head, _)| !head.is_empty())?;
    if let Some((path, line)) = head.rsplit_once(':').filter(|(path, _)| !path.is_empty())
        && let Some(at) = line_and_column(line, tail)
    {
        return Some((path, at));
    }
    let at = match tail.split_once('-') {
        Some((first, last)) => line_range(first, last)?,
        None => one_line(tail)?,
    };
    Some((head, at))
}

/// The lines a `#L42`, `#L42C7` or `#L42-L50` fragment (without its `#`) names.
pub(in crate::model) fn parse_fragment_loc(fragment: &str) -> Option<FileLocation> {
    let lines = fragment.strip_prefix(['L', 'l'])?;
    if let Some((first, last)) = lines.split_once("-L").or_else(|| lines.split_once("-l")) {
        return line_range(first, last);
    }
    match lines.split_once(['C', 'c']) {
        Some((line, column)) => line_and_column(line, column),
        None => one_line(lines),
    }
}

fn one_line(line: &str) -> Option<FileLocation> {
    Some(FileLocation { line: Some(counted(line)?), ..FileLocation::default() })
}

fn line_and_column(line: &str, column: &str) -> Option<FileLocation> {
    Some(FileLocation { line: Some(counted(line)?), end_line: None, column: Some(counted(column)?) })
}

fn line_range(first: &str, last: &str) -> Option<FileLocation> {
    let first = counted(first)?;
    let last = counted(last).filter(|last| *last >= first)?;
    Some(FileLocation { line: Some(first), end_line: Some(last), column: None })
}

/// A line or column number, which are counted from 1.
fn counted(number: &str) -> Option<u32> {
    number.parse().ok().filter(|n| *n > 0)
}

fn looks_like_file_path(path: &str) -> bool {
    if matches!(path, "" | "." | "..") || path.ends_with('/') {
        return false;
    }
    let named = path.chars().any(char::is_alphanumeric);
    if ["/", "~/", "./", "../"].iter().any(|start| path.starts_with(start)) {
        return named && path.len() > 2;
    }
    if path.contains('/') {
        return named && path.split('/').all(|part| !part.is_empty());
    }
    looks_like_file_name(Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(""))
}

/// Whether `name` is a file's that is known without an extension, or ends in
/// what may be one.
fn looks_like_file_name(name: &str) -> bool {
    if matches!(name, "Makefile" | "Dockerfile" | "Containerfile" | "Justfile" | "justfile" | "LICENSE" | "README") {
        return true;
    }
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    !stem.is_empty()
        && (1..=10).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.chars().any(|c| c.is_ascii_alphabetic())
}

pub(in crate::model) fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
