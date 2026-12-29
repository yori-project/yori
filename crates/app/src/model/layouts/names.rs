//! What a layout can be called: its folder's name is its only one.

use super::{YORI, is_unseen};

/// The longest name, in characters.
const LONGEST: usize = 64;
/// The names of Yori's own layouts, those to come among them.
const YORIS: [&str; 4] = [YORI, "focus", "agents", "scene"];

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
    if YORIS.iter().any(|yoris| same(yoris, name)) {
        return Err(NameRefused::Yoris);
    }
    Ok(true)
}

/// What a folder's name can't have on every system.
const NOT_EVERYWHERE: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];

/// Whether `name` can be a new layout's: any [`allowed`] one that is a
/// folder's name on every system, as layouts are passed on.
pub fn new_name(name: &str) -> Result<(), NameRefused> {
    let everywhere = !name.contains(NOT_EVERYWHERE) && !name.ends_with(['.', ' ']) && !name.starts_with(' ');
    match allowed(name)? {
        true if everywhere => Ok(()),
        _ => Err(NameRefused::NotAName),
    }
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
