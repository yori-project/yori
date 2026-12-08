//! Telling an emoji from text: a presentation selector, a keycap, a flag,
//! or a pictograph that is an emoji by default. Its own module as the rule
//! both terminals and UI text draw emoji by.

/// Whether a cell's text is drawn as an emoji: an emoji presentation
/// selector, a keycap, a flag, or a character that is an emoji by default
/// taking two cells.
pub fn is_emoji(text: &str, wide: bool) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else { return false };
    if text.contains('\u{FE0F}') || text.contains('\u{20E3}') {
        return true;
    }
    if text.contains('\u{FE0E}') {
        return false;
    }
    let c = first as u32;
    // Pictographs, symbols and flags (regional indicators, in the first range).
    wide && matches!(c, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF)
}

/// Whether `c` is an emoji with no presentation selector, in UI text,
/// which has no cells to say so as a terminal's wide pictograph does: the
/// pictographs from U+1F000.
pub(super) fn emoji_by_default(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF)
}
