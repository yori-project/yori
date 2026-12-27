//! The name a person gives something the app lists (a snippet, a quick
//! action): one line, which can't pass for another.

/// The longest name, in characters: all that Jump anywhere searches.
pub const MAX_NAME: usize = super::jump::MAX_TITLE;

/// `name` as it is kept and shown: no control characters, and none that
/// change the direction of the text around them. `missing` is said of an
/// empty one.
pub(super) fn kept_name(name: &str, missing: &str) -> Result<String, String> {
    let kept: String = name.chars().filter(|c| !c.is_control() && !changes_direction(*c)).collect();
    let kept = kept.trim();
    match kept.chars().count() {
        0 => Err(missing.into()),
        n if n > MAX_NAME => Err(format!("a name can have {MAX_NAME} characters, and this one has {n}")),
        _ => Ok(kept.to_string()),
    }
}

/// Unicode's direction marks, embeddings, overrides and isolates, and its
/// line and paragraph separators.
fn changes_direction(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
