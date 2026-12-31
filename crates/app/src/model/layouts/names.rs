//! What a layout can be called: its folder's name is its only one.

use super::{YORI, is_unseen, scene};
use crate::language::messages::layouts;
use crate::language::{Said, Theirs};

/// The label in both layout pickers. A person's folder keeps its spelling.
pub(crate) fn display(name: &str) -> Said {
    match name {
        YORI => layouts::yoris().into(),
        "focus" => layouts::focus().into(),
        "agents" => layouts::agents().into(),
        scene::NAME => layouts::scene().into(),
        "zen-cockpit" => layouts::zen_cockpit().into(),
        "command-deck" => layouts::command_deck().into(),
        "glass" => layouts::glass().into(),
        _ => Theirs::name(name).into(),
    }
}

/// The longest name, in characters.
const LONGEST: usize = 64;

/// Why a folder in `layouts/` is no layout a window can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameRefused {
    /// It is too long, or has a character that can't be seen.
    NotAName,
    /// It is one of Yori's own.
    Yoris,
}

/// Whether a folder called `name` is a layout: one whose name starts with a
/// dot is passed over, and not refused.
pub fn allowed(name: &str) -> Result<bool, NameRefused> {
    if name.starts_with('.') {
        return Ok(false);
    }
    let seen = !name.contains(['/', '\\']) && !name.chars().any(is_unseen);
    if name.is_empty() || name.chars().nth(LONGEST).is_some() || !seen {
        return Err(NameRefused::NotAName);
    }
    if super::shipped(name).is_some() || same(YORI, name) {
        return Err(NameRefused::Yoris);
    }
    Ok(true)
}

/// What a folder's name can't have on every system.
const NOT_EVERYWHERE: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];

/// Whether `name` can be a new layout's: any [`allowed`] one that is a
/// folder's name on every system, as layouts are passed on.
pub fn new_name(name: &str) -> Result<LayoutName, NameRefused> {
    let everywhere = !name.contains(NOT_EVERYWHERE) && !name.ends_with(['.', ' ']) && !name.starts_with(' ');
    match allowed(name)? {
        true if everywhere && !device(name) => Ok(LayoutName(name.into())),
        _ => Err(NameRefused::NotAName),
    }
}

/// A portable single directory component, validated for writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutName(String);

impl LayoutName {
    /// The directory spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn device(name: &str) -> bool {
    let stem = name.split_once('.').map_or(name, |(stem, _)| stem).trim_end_matches(' ').to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return true;
    }
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    port.is_some_and(|suffix| matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

/// Whether two names are one layout's: without regard to case, on every
/// system.
pub fn same(a: &str, b: &str) -> bool {
    a.chars().map(simple_lower).eq(b.chars().map(simple_lower))
}

/// `c` in lower case, where that is one character.
fn simple_lower(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(lower), None) => lower,
        _ => c,
    }
}
