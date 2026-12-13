//! What a key typed into a pane is, for guessing: printable characters,
//! Backspace/Delete, cursor motion (character, word, line), and word/line
//! deletion in both legacy and CSI u / enhanced keyboard encodings.

/// How a backward-word delete defines word boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordKind {
    /// Whitespace-delimited (`Ctrl+W`, `unix-word-rubout`).
    Space,
    /// Alphanumeric word (`Option/Alt+Backspace`, `backward-kill-word`).
    Alnum,
}

/// What a key typed into a pane is, for guessing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// One printable character, as the program would echo it.
    Char(char),
    /// Backspace (DEL or BS).
    Backspace,
    /// Forward delete (`Delete` / `\x1b[3~`).
    Delete,
    /// Delete the word before the cursor (`Ctrl+W` or `Alt/Option+Backspace`).
    DeleteWord(WordKind),
    /// Delete from cursor back to line start (`Ctrl+U` / `⌘Backspace`).
    DeleteToLineStart,
    /// Delete from cursor to end of line (`Ctrl+K`).
    DeleteToLineEnd,
    /// Move cursor left one cell.
    Left,
    /// Move cursor right one cell.
    Right,
    /// Move cursor left one word (`Alt/Option+Left`, `Alt+B`, `Ctrl+Left`).
    WordLeft,
    /// Move cursor right one word (`Alt/Option+Right`, `Alt+F`, `Ctrl+Right`).
    WordRight,
    /// Move cursor to start of line (`Ctrl+A`, `⌘←`, `Home`).
    LineStart,
    /// Move cursor to end of line (`Ctrl+E`, `⌘→`, `End`).
    LineEnd,
    /// Anything else: nothing is guessed (and disarms shell-prompt prediction).
    Other,
}

impl Key {
    /// What the bytes a key sent (as its terminal encodes them) are.
    pub fn of(bytes: &[u8]) -> Key {
        if let Some(k) = parse_control(bytes).or_else(|| parse_escape(bytes)) {
            return k;
        }
        if bytes.starts_with(b"\x1b[") && bytes.ends_with(b"u") {
            return parse_csi_u(bytes);
        }
        parse_plain_char(bytes)
    }
}

fn parse_control(bytes: &[u8]) -> Option<Key> {
    Some(match bytes {
        [0x7f] | [0x08] => Key::Backspace,
        [0x17] => Key::DeleteWord(WordKind::Space),
        [0x15] => Key::DeleteToLineStart,
        [0x0b] => Key::DeleteToLineEnd,
        [0x01] => Key::LineStart,
        [0x05] => Key::LineEnd,
        _ => return None,
    })
}

fn parse_escape(bytes: &[u8]) -> Option<Key> {
    Some(match bytes {
        b"\x1b\x7f" | b"\x1b\x08" => Key::DeleteWord(WordKind::Alnum),
        b"\x1b[3~" | b"\x1b[3;1~" => Key::Delete,
        b"\x1b[C" | b"\x1bOC" | b"\x1b[1;1C" => Key::Right,
        b"\x1b[D" | b"\x1bOD" | b"\x1b[1;1D" => Key::Left,
        b"\x1bb" | b"\x1b[1;3D" | b"\x1b[1;5D" | b"\x1b[1;9D" => Key::WordLeft,
        b"\x1bf" | b"\x1b[1;3C" | b"\x1b[1;5C" | b"\x1b[1;9C" => Key::WordRight,
        b"\x1b[H" | b"\x1bOH" | b"\x1b[1~" | b"\x1b[1;1H" => Key::LineStart,
        b"\x1b[F" | b"\x1bOF" | b"\x1b[4~" | b"\x1b[1;1F" => Key::LineEnd,
        _ => return None,
    })
}

fn parse_plain_char(bytes: &[u8]) -> Key {
    let Ok(text) = std::str::from_utf8(bytes) else { return Key::Other };
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if is_narrow_printable(c) => Key::Char(c),
        _ => Key::Other,
    }
}

/// Parse an enhanced-keyboard CSI u press sequence:
/// - unmodified Backspace (`127`/`8`) -> `Key::Backspace`
/// - Alt+Backspace (`mods == 3`) -> `Key::DeleteWord(Alnum)`
/// - Ctrl+W / Ctrl+U / Ctrl+K / Ctrl+A / Ctrl+E (`mods == 5`) -> editing keys
/// - Alt+B / Alt+F (`mods == 3`) -> `WordLeft` / `WordRight`
/// - unmodified (`1`) or Shift-only (`2`) printable char -> `Key::Char`
///
/// Release events (`:3`) and unsupported modifiers return `Other`.
fn parse_csi_u(bytes: &[u8]) -> Key {
    let Ok(body) = std::str::from_utf8(&bytes[2..bytes.len() - 1]) else {
        return Key::Other;
    };
    let mut parts = body.split(';');
    let Some(key_part) = parts.next() else { return Key::Other };
    let mod_part = parts.next();
    if parts.next().is_some() {
        return Key::Other;
    }
    let Some(mods) = parse_csi_u_mods(mod_part) else {
        return Key::Other;
    };
    let Some((base, shifted)) = parse_csi_u_key(key_part) else {
        return Key::Other;
    };
    csi_u_to_key(base, shifted, mods)
}

fn parse_csi_u_key(key_part: &str) -> Option<(u32, Option<u32>)> {
    let mut key_subs = key_part.split(':');
    let base = key_subs.next()?.parse::<u32>().ok()?;
    let shifted = key_subs.next().and_then(|s| (!s.is_empty()).then(|| s.parse::<u32>().ok()).flatten());
    Some((base, shifted))
}

fn csi_u_to_key(base: u32, shifted: Option<u32>, mods: u32) -> Key {
    if let Some(key) = csi_u_editing(mods, base) {
        return key;
    }
    match mods {
        1 => narrow_char(base),
        2 => narrow_char(shifted.unwrap_or(0)),
        _ => Key::Other,
    }
}

fn csi_u_editing(mods: u32, base: u32) -> Option<Key> {
    Some(match (mods, base) {
        (1, 127 | 8) => Key::Backspace,
        (3, 127 | 8) => Key::DeleteWord(WordKind::Alnum),
        (3, 98) => Key::WordLeft,
        (3, 102) => Key::WordRight,
        (5, 119) => Key::DeleteWord(WordKind::Space),
        (5, 117) => Key::DeleteToLineStart,
        (5, 107) => Key::DeleteToLineEnd,
        (5, 97) => Key::LineStart,
        (5, 101) => Key::LineEnd,
        _ => return None,
    })
}

fn narrow_char(cp: u32) -> Key {
    char::from_u32(cp).filter(|&c| is_narrow_printable(c)).map_or(Key::Other, Key::Char)
}

/// Returns the modifier bitmask+1 (`1` = none, `2` = Shift, `3` = Alt,
/// `5` = Ctrl) if this is a press or repeat event; `None` for releases or
/// other modifier combinations.
fn parse_csi_u_mods(mod_part: Option<&str>) -> Option<u32> {
    let Some(part) = mod_part else { return Some(1) };
    let mut subs = part.split(':');
    let mods = subs.next()?.parse::<u32>().ok()?;
    if let Some(event_type) = subs.next()
        && event_type != "1"
        && event_type != "2"
    {
        // Event type 3 is key release.
        return None;
    }
    matches!(mods, 1 | 2 | 3 | 5).then_some(mods)
}

/// Whether `c` is printable and surely one cell wide: ASCII, and the
/// Latin, Greek and Cyrillic letters (no combining marks). Wider or
/// zero-width characters, whose cells the program might count otherwise,
/// are never guessed.
fn is_narrow_printable(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{A0}'..='\u{2FF}' | '\u{370}'..='\u{482}' | '\u{48A}'..='\u{52F}')
}
