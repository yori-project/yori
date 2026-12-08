//! The file viewer's highlighting: tree-sitter (MIT) with
//! a fixed set of grammar crates, each MIT and pinned exactly in
//! `Cargo.toml`, and our own colour roles, which the theme files colour
//! (`[syntax]`). A file is highlighted as the language its name says, up
//! to 1 MiB (`viewer::HIGHLIGHT_MAX`); anything else is drawn plain.
//!
//! The languages (21, one past the first limit of 20, to keep
//! Dockerfile, which was on the first list): Rust, C, C++, Go,
//! Python, JavaScript, TypeScript, TSX, JSON, TOML, YAML, Bash, HTML, CSS,
//! Markdown, Java, Ruby, Lua, SQL, Make and Dockerfile
//! (`tree-sitter-containerfile`). No injections: a language's embedded code,
//! such as the shell in a Dockerfile's `RUN` line, is plain.

use tree_sitter_highlight::{HighlightEvent, Highlighter};

mod language;

pub use language::{Language, language_of};

/// What a highlighted span is, for its colour: a theme's `[syntax]` table
/// colours each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// `fn`, `if`, `return`.
    Keyword,
    /// Strings and characters.
    String,
    /// Comments.
    Comment,
    /// Numbers.
    Number,
    /// Functions and methods, where they are named or called.
    Function,
    /// Types.
    Type,
    /// Constants, booleans, built-in values.
    Constant,
    /// Fields and properties.
    Property,
    /// Markup tags (HTML), headings and links (Markdown).
    Tag,
    /// Attributes and macros.
    Attribute,
    /// Operators.
    Operator,
    /// Brackets and separators.
    Punctuation,
    /// Escapes in strings, and other special text.
    Escape,
}

impl Role {
    /// Its key in a theme's `[syntax]` table, and in `state`.
    pub fn key(self) -> &'static str {
        match self {
            Role::Keyword => "keyword",
            Role::String => "string",
            Role::Comment => "comment",
            Role::Number => "number",
            Role::Function => "function",
            Role::Type => "type",
            Role::Constant => "constant",
            Role::Property => "property",
            Role::Tag => "tag",
            Role::Attribute => "attribute",
            Role::Operator => "operator",
            Role::Punctuation => "punctuation",
            Role::Escape => "escape",
        }
    }

    /// Every role, in order.
    pub const ALL: [Role; 13] = [
        Role::Keyword,
        Role::String,
        Role::Comment,
        Role::Number,
        Role::Function,
        Role::Type,
        Role::Constant,
        Role::Property,
        Role::Tag,
        Role::Attribute,
        Role::Operator,
        Role::Punctuation,
        Role::Escape,
    ];
}

/// The capture names the grammars' queries use that we colour, each
/// with its role. tree-sitter matches a capture to the longest of these
/// it starts with (`function.method` is `function`).
const NAMES: [(&str, Role); 26] = [
    ("keyword", Role::Keyword),
    ("conditional", Role::Keyword),
    ("repeat", Role::Keyword),
    ("include", Role::Keyword),
    ("string", Role::String),
    ("character", Role::String),
    ("comment", Role::Comment),
    ("number", Role::Number),
    ("float", Role::Number),
    ("function", Role::Function),
    ("constructor", Role::Type),
    ("type", Role::Type),
    ("constant", Role::Constant),
    ("boolean", Role::Constant),
    ("variable.builtin", Role::Constant),
    ("property", Role::Property),
    ("field", Role::Property),
    ("tag", Role::Tag),
    ("text.title", Role::Tag),
    ("text.uri", Role::Tag),
    ("markup.heading", Role::Tag),
    ("attribute", Role::Attribute),
    ("label", Role::Attribute),
    ("operator", Role::Operator),
    ("punctuation", Role::Punctuation),
    ("escape", Role::Escape),
];

/// A highlighted run of one line: its bytes `start..end`, and its role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// Where it starts in the line, in bytes.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// What it is.
    pub role: Role,
}

/// Highlight `lines` (a file's lines as drawn) as `language`: each line's
/// spans. `None` if the language's query doesn't load or highlighting
/// fails (the file is then drawn plain, saying so).
pub fn highlight(language: Language, lines: &[String]) -> Option<Vec<Vec<Span>>> {
    let config = language.config()?;
    let source = lines.join("\n");
    let starts = LineStarts::of(lines);
    let mut out: Vec<Vec<Span>> = vec![Vec::new(); lines.len()];
    let mut highlighter = Highlighter::new();
    let events = highlighter.highlight(config, source.as_bytes(), None, None, |_| None).ok()?;
    let mut roles: Vec<Role> = Vec::new();
    for event in events {
        match event.ok()? {
            HighlightEvent::HighlightStart(h) => roles.push(NAMES[h.0].1),
            HighlightEvent::HighlightEnd => {
                roles.pop();
            }
            HighlightEvent::Source { start, end } => {
                let Some(&role) = roles.last() else { continue };
                starts.split(&mut out, start, end, role);
            }
        }
    }
    Some(out)
}

/// A file's lines, and where each starts in them joined by `\n`.
struct LineStarts<'a> {
    lines: &'a [String],
    starts: Vec<usize>,
}

impl<'a> LineStarts<'a> {
    fn of(lines: &'a [String]) -> LineStarts<'a> {
        let mut starts = Vec::with_capacity(lines.len());
        let mut at = 0;
        for line in lines {
            starts.push(at);
            at += line.len() + 1;
        }
        LineStarts { lines, starts }
    }

    /// Add the span of `role` from `start` to `end` of the joined text to
    /// `out`, split at line ends: a span never crosses one.
    fn split(&self, out: &mut [Vec<Span>], start: usize, end: usize, role: Role) {
        let mut line = self.starts.partition_point(|&s| s <= start).saturating_sub(1);
        let mut from = start;
        while from < end && line < self.lines.len() {
            let line_start = self.starts[line];
            let line_end = line_start + self.lines[line].len();
            let to = end.min(line_end);
            if to > from {
                out[line].push(Span { start: from - line_start, end: to - line_start, role });
            }
            line += 1;
            from = line_end + 1;
        }
    }
}

#[cfg(test)]
mod tests;
