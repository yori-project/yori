//! Matching a daemon-reported [`Program`] against catalog entries.
//!
//! Precedence, first match wins (catalog order within each tier):
//! 1. Exact `match` on `program.script` (an agent or specific CLI run through
//!    an interpreter always wins over the runtime or script language).
//! 2. Case-insensitive `match_ext` on `program.script` (suffix after the last
//!    `.`, requiring a non-empty stem so `.ts` does not match).
//! 3. Exact `match` on `program.name`.
//! 4. Version-stripped `match` on `program.name` (dot-version suffix first,
//!    then all trailing digits and dots: `python3.12` -> `python3` -> `python`,
//!    `node22` -> `node`, `ruby3.3` -> `ruby`).

use super::Entry;
use yori_client::Program;

/// A file extension for `match_ext`: 1 to 16 lowercase ASCII letters or digits,
/// with no leading dot.
pub(super) fn is_ext(s: &str) -> bool {
    !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// Find the catalog entry matching `program` according to the four-tier order.
pub(super) fn find<'a>(entries: &'a [Entry], program: &Program) -> Option<&'a Entry> {
    if let Some(script) = program.script.as_deref() {
        if let Some(entry) = by_name(entries, script) {
            return Some(entry);
        }
        if let Some(ext) = script_ext(script)
            && let Some(entry) = by_ext(entries, ext)
        {
            return Some(entry);
        }
    }
    if let Some(entry) = by_name(entries, &program.name) {
        return Some(entry);
    }
    for candidate in version_candidates(&program.name) {
        if let Some(entry) = by_name(entries, candidate) {
            return Some(entry);
        }
    }
    None
}

fn by_name<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.matches.iter().any(|m| m == name))
}

fn by_ext<'a>(entries: &'a [Entry], ext: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.match_exts.iter().any(|m| m.eq_ignore_ascii_case(ext)))
}

/// The extension of `script` after its last `.`, if both stem and extension
/// are non-empty.
fn script_ext(script: &str) -> Option<&str> {
    let (stem, ext) = script.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then_some(ext)
}

/// Version-stripped prefixes of `name`, most specific first.
///
/// Only strips a tail made of ASCII digits and dots that contains at least one
/// digit, and never yields an empty prefix.
fn version_candidates(name: &str) -> Vec<&str> {
    let bytes = name.as_bytes();
    let tail_start = bytes.iter().rposition(|b| !(b.is_ascii_digit() || *b == b'.')).map_or(0, |i| i + 1);
    if tail_start == 0 || tail_start == bytes.len() {
        return Vec::new();
    }
    let tail = &bytes[tail_start..];
    if !tail.iter().any(u8::is_ascii_digit) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(2);
    // Dot-version suffix first (`python3.12` -> `python3`), then full suffix
    // (`python3.12` -> `python`, `node22` -> `node`).
    if let Some(dot_offset) = tail.iter().position(|&b| b == b'.')
        && dot_offset > 0
    {
        out.push(&name[..tail_start + dot_offset]);
    }
    out.push(&name[..tail_start]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::catalog::{Catalog, parse};

    const TOOLS: &str = r##"
[[program]]
id = "fake-agent"
name = "Fake Agent"
kind = "agent"
match = ["fake-agent", "agent.ts"]
detect = "fake-agent"
start = ["fake-agent"]
mark = { letters = "FA", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "node"
name = "Node.js"
kind = "tool"
match = ["node"]
mark = { letters = "JS", background = "#5FA04E", foreground = "#071806" }

[[program]]
id = "typescript"
name = "TypeScript"
kind = "tool"
match = ["tsc", "tsx", "ts-node"]
match_ext = ["ts", "tsx", "mts", "cts"]
mark = { letters = "TS", background = "#3178C6", foreground = "#FFFFFF" }

[[program]]
id = "python"
name = "Python"
kind = "tool"
match = ["python", "python3"]
mark = { letters = "Py", background = "#3776AB", foreground = "#FFFFFF" }

[[program]]
id = "py3-only"
name = "Py3Only"
kind = "tool"
match = ["py3only3"]
mark = { letters = "P3", background = "#3776AB", foreground = "#FFFFFF" }
"##;

    fn prog(name: &str, script: Option<&str>) -> Program {
        Program { name: name.into(), script: script.map(String::from) }
    }

    #[test]
    fn exact_script_beats_script_extension_and_runtime() {
        let (cat, _) = Catalog::of(parse(TOOLS).unwrap());
        // Agent script ending in .ts still matches the agent, not TypeScript or Node.
        assert_eq!(cat.find(&prog("node", Some("agent.ts"))).map(|e| e.id.as_str()), Some("fake-agent"));
    }

    #[test]
    fn script_extension_matches_typescript_while_js_and_repl_match_node() {
        let (cat, _) = Catalog::of(parse(TOOLS).unwrap());
        assert_eq!(cat.find(&prog("node", Some("server.ts"))).map(|e| e.id.as_str()), Some("typescript"));
        assert_eq!(cat.find(&prog("node", Some("App.TSX"))).map(|e| e.id.as_str()), Some("typescript"));
        assert_eq!(cat.find(&prog("bun", Some("index.mts"))).map(|e| e.id.as_str()), Some("typescript"));
        assert_eq!(cat.find(&prog("deno", Some("mod.cts"))).map(|e| e.id.as_str()), Some("typescript"));
        assert_eq!(cat.find(&prog("node", Some("server.js"))).map(|e| e.id.as_str()), Some("node"));
        assert_eq!(cat.find(&prog("node", None)).map(|e| e.id.as_str()), Some("node"));
        // Leading dot with no stem is not an extension match.
        assert_eq!(cat.find(&prog("node", Some(".ts"))).map(|e| e.id.as_str()), Some("node"));
    }

    #[test]
    fn versioned_binaries_strip_version_suffix() {
        let (cat, _) = Catalog::of(parse(TOOLS).unwrap());
        assert_eq!(cat.find(&prog("python3.12", None)).map(|e| e.id.as_str()), Some("python"));
        assert_eq!(cat.find(&prog("python3.12", Some("app.py"))).map(|e| e.id.as_str()), Some("python"));
        assert_eq!(cat.find(&prog("node22", None)).map(|e| e.id.as_str()), Some("node"));
        assert_eq!(cat.find(&prog("py3only3.11", None)).map(|e| e.id.as_str()), Some("py3-only"));
        // Pure version string never matches anything.
        assert!(cat.find(&prog("2.1.319", None)).is_none());
        // Trailing dots without digits are not version suffixes.
        assert!(cat.find(&prog("node...", None)).is_none());
    }
}
