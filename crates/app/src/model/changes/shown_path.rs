//! A path as a question shows it: quoted as git quotes it, its control
//! characters escaped, and its Unicode format characters (direction
//! overrides and isolates, zero-width marks) and line and paragraph
//! separators written as `\u{202e}`, so a file's name can't reorder or
//! break the line it sits in or pass for another.

use yori_client::git::diff::quote;

/// `path` as a question about it shows it.
pub fn shown_path(path: &str) -> String {
    quote(path).chars().map(shown_char).collect()
}

/// One character as shown: itself, or its escape when it is a format
/// character or a line or paragraph separator (which git leaves as it is).
pub fn shown_char(c: char) -> String {
    if is_format(c) || matches!(c, '\u{2028}' | '\u{2029}') { format!("\\u{{{:x}}}", c as u32) } else { c.to_string() }
}

/// Unicode's format characters (general category Cf): invisible, they
/// change how the text around them is laid out.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

#[cfg(test)]
mod tests {
    use super::shown_path;

    #[test]
    fn a_plain_path_is_shown_as_it_is() {
        assert_eq!(shown_path("src/main.rs"), "src/main.rs");
    }

    #[test]
    fn a_control_character_is_escaped_as_git_quotes_it() {
        assert_eq!(shown_path("a\nb.rs"), "\"a\\nb.rs\"");
    }

    #[test]
    fn a_direction_override_or_zero_width_mark_is_written_out() {
        // Shown raw, the override would make "evil" + U+202E + "txt.exe" read as "evilexe.txt".
        assert_eq!(shown_path("evil\u{202e}txt.exe"), "evil\\u{202e}txt.exe");
        assert_eq!(shown_path("a\u{200b}b\u{2066}c"), "a\\u{200b}b\\u{2066}c");
        assert_eq!(shown_path("\u{feff}x"), "\\u{feff}x");
    }

    #[test]
    fn a_line_or_paragraph_separator_is_written_out() {
        assert_eq!(shown_path("a\u{2028}b\u{2029}c"), "a\\u{2028}b\\u{2029}c");
    }
}
