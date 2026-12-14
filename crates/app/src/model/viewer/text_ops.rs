//! Pure text helpers shared by the inline editor: line endings, grapheme and
//! word boundaries, visual-column projection for tabs/control characters, and
//! lossless byte encoding back to disk.

use super::TAB_WIDTH;
use super::doc::Encoding;
use unicode_segmentation::UnicodeSegmentation;

/// Line-ending convention preserved across edits and saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnding {
    /// Unix `\n`.
    #[default]
    Lf,
    /// Windows `\r\n`.
    CrLf,
}

impl LineEnding {
    /// Detect from raw decoded text: `\r\n` if the first newline is preceded by `\r`.
    pub fn detect(text: &str) -> Self {
        match text.find('\n') {
            Some(i) if i > 0 && text.as_bytes()[i - 1] == b'\r' => Self::CrLf,
            _ => Self::Lf,
        }
    }
}

/// Normalize decoded file text for the rope, preserving line-ending and trailing
/// newline metadata so saving reproduces identical bytes when unedited.
pub fn normalize_for_buffer(text: &str) -> (String, LineEnding, bool) {
    let ending = LineEnding::detect(text);
    let mut normalized = if ending == LineEnding::CrLf { text.replace("\r\n", "\n") } else { text.to_string() };
    let trailing_newline = normalized.ends_with('\n');
    if trailing_newline {
        normalized.pop();
    }
    (normalized, ending, trailing_newline)
}

/// Encode buffer text losslessly back to disk bytes according to its encoding,
/// BOM, line endings, and trailing newline flag.
pub fn encode_bytes(
    text: &str,
    encoding: Encoding,
    bom: bool,
    line_ending: LineEnding,
    trailing_newline: bool,
) -> Vec<u8> {
    let mut full = if line_ending == LineEnding::CrLf { text.replace('\n', "\r\n") } else { text.to_string() };
    if trailing_newline {
        match line_ending {
            LineEnding::Lf => full.push('\n'),
            LineEnding::CrLf => full.push_str("\r\n"),
        }
    }
    match encoding {
        Encoding::Utf8 | Encoding::NotUtf8 => {
            let mut out = Vec::with_capacity(full.len() + if bom { 3 } else { 0 });
            if bom {
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            out.extend_from_slice(full.as_bytes());
            out
        }
        Encoding::Utf16Le => {
            let mut out = Vec::with_capacity(2 + full.len() * 2);
            out.extend_from_slice(&[0xFF, 0xFE]);
            for unit in full.encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        Encoding::Utf16Be => {
            let mut out = Vec::with_capacity(2 + full.len() * 2);
            out.extend_from_slice(&[0xFE, 0xFF]);
            for unit in full.encode_utf16() {
                out.extend_from_slice(&unit.to_be_bytes());
            }
            out
        }
    }
}

/// Visual cell width of a single character `c` at current visual column `vis_col`,
/// matching [`super::doc::shown_lines`] (tabs to 4-space stops, control chars escaped).
pub fn char_visual_width(c: char, vis_col: usize) -> usize {
    match c {
        '\t' => TAB_WIDTH - (vis_col % TAB_WIDTH),
        c if c.is_control() => escaped_width(c),
        _ => 1,
    }
}

/// Width of an escaped control character (`\x1b` -> 4, `\u{85}` -> 6, etc.).
fn escaped_width(c: char) -> usize {
    if (c as u32) < 0x100 { 4 } else { format!("\\u{{{:x}}}", c as u32).len() }
}

/// Visual cell column corresponding to char offset `char_col` in `line`.
pub fn visual_col_of(line: &str, char_col: usize) -> usize {
    let mut vis = 0;
    for (i, c) in line.chars().enumerate() {
        if i >= char_col {
            break;
        }
        vis += char_visual_width(c, vis);
    }
    vis
}

/// Nearest char offset in `line` for visual cell column `target_vis`.
pub fn char_col_of(line: &str, target_vis: usize) -> usize {
    let mut vis = 0;
    for (i, c) in line.chars().enumerate() {
        let w = char_visual_width(c, vis);
        if target_vis < vis + w.div_ceil(2) {
            return i;
        }
        vis += w;
    }
    line.chars().count()
}

/// Previous grapheme boundary (in char indices) before `char_col` in `line`.
pub fn prev_grapheme(line: &str, char_col: usize) -> usize {
    let mut prev = 0;
    let mut chars = 0;
    for g in line.graphemes(true) {
        let len = g.chars().count();
        if chars + len >= char_col {
            return if chars < char_col { chars } else { prev };
        }
        prev = chars;
        chars += len;
    }
    prev
}

/// Next grapheme boundary (in char indices) after `char_col` in `line`.
pub fn next_grapheme(line: &str, char_col: usize) -> usize {
    let mut chars = 0;
    for g in line.graphemes(true) {
        let len = g.chars().count();
        chars += len;
        if chars > char_col {
            return chars;
        }
    }
    chars
}

/// Character class for code-editor word movement and double-click selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Word,
    Space,
    Punct,
}

fn classify(c: char) -> CharClass {
    if c.is_alphanumeric() || c == '_' {
        CharClass::Word
    } else if c.is_whitespace() {
        CharClass::Space
    } else {
        CharClass::Punct
    }
}

/// Start of the previous word/token from `char_col` in `line`.
pub fn word_left(line: &str, char_col: usize) -> usize {
    let chars: Vec<char> = line.chars().collect();
    let mut i = char_col.min(chars.len());
    while i > 0 && classify(chars[i - 1]) == CharClass::Space {
        i -= 1;
    }
    if i == 0 {
        return 0;
    }
    let kind = classify(chars[i - 1]);
    while i > 0 && classify(chars[i - 1]) == kind {
        i -= 1;
    }
    i
}

/// End of the next word/token from `char_col` in `line`.
pub fn word_right(line: &str, char_col: usize) -> usize {
    let chars: Vec<char> = line.chars().collect();
    let mut i = char_col.min(chars.len());
    while i < chars.len() && classify(chars[i]) == CharClass::Space {
        i += 1;
    }
    if i >= chars.len() {
        return chars.len();
    }
    let kind = classify(chars[i]);
    while i < chars.len() && classify(chars[i]) == kind {
        i += 1;
    }
    i
}

/// `(start, end)` char indices of the word/run at `char_col` (for double-click or `⌘D`).
pub fn word_bounds(line: &str, char_col: usize) -> (usize, usize) {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    let pivot = if char_col < chars.len() && classify(chars[char_col]) == CharClass::Word {
        char_col
    } else if char_col > 0 && classify(chars[char_col - 1]) == CharClass::Word {
        char_col - 1
    } else {
        char_col.min(chars.len() - 1)
    };
    let kind = classify(chars[pivot]);
    let mut start = pivot;
    while start > 0 && classify(chars[start - 1]) == kind {
        start -= 1;
    }
    let mut end = pivot + 1;
    while end < chars.len() && classify(chars[end]) == kind {
        end += 1;
    }
    (start, end)
}

/// Leading spaces and tabs of `line`, for auto-indent on Enter.
pub fn leading_indent(line: &str) -> String {
    line.chars().take_while(|&c| c == ' ' || c == '\t').collect()
}

/// Char index of the first non-whitespace character in `line` (or 0 if blank).
pub fn first_non_blank(line: &str) -> usize {
    line.chars().position(|c| c != ' ' && c != '\t').unwrap_or(0)
}
