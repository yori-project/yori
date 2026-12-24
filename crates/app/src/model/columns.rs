//! How much room text takes, counted in letters: a full-width one, as kanji
//! and kana are, takes two. For a least width said as a number of letters.

use unicode_width::{UnicodeWidthChar as _, UnicodeWidthStr as _};

/// How many letters wide `text` is.
pub fn columns(text: &str) -> usize {
    text.width()
}

/// The start of `text`, at most `most` letters wide.
pub fn first_columns(text: &str, most: usize) -> &str {
    let mut used = 0;
    let past = text.char_indices().find(|(_, c)| {
        used += c.width().unwrap_or(0);
        used > most
    });
    &text[..past.map_or(text.len(), |(at, _)| at)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_width_letter_counts_as_two() {
        assert_eq!((columns("api"), columns("設定"), columns("設定api")), (3, 4, 7));
        assert_eq!(first_columns("deploy", 4), "depl");
        assert_eq!(first_columns("設定ファイル", 5), "設定");
        assert_eq!(first_columns("api", 5), "api");
    }
}
