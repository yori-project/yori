//! What a key typed into a pane is, for guessing: only one narrow printable
//! character, Backspace and the cursor moving right guess anything.

/// What a key typed into a pane is, for guessing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// One printable character, as the program would echo it.
    Char(char),
    /// Backspace (DEL or BS).
    Backspace,
    /// The cursor moving right.
    Right,
    /// Anything else: nothing is guessed.
    Other,
}

impl Key {
    /// What the bytes a key sent (as its terminal encodes them) are.
    pub fn of(bytes: &[u8]) -> Key {
        match bytes {
            [0x7f] | [0x08] => Key::Backspace,
            b"\x1b[C" | b"\x1bOC" => Key::Right,
            _ => {
                let Ok(text) = std::str::from_utf8(bytes) else { return Key::Other };
                let mut chars = text.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if is_narrow_printable(c) => Key::Char(c),
                    _ => Key::Other,
                }
            }
        }
    }
}

/// Whether `c` is printable and surely one cell wide: ASCII, and the
/// Latin, Greek and Cyrillic letters (no combining marks). Wider or
/// zero-width characters, whose cells the program might count otherwise,
/// are never guessed.
fn is_narrow_printable(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{A0}'..='\u{2FF}' | '\u{370}'..='\u{482}' | '\u{48A}'..='\u{52F}')
}
