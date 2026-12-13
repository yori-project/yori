//! What a key typed into a pane is, for guessing: one narrow printable
//! character, Backspace, or the cursor moving left/right (in both legacy
//! encodings and CSI u / enhanced keyboard encodings).

/// What a key typed into a pane is, for guessing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// One printable character, as the program would echo it.
    Char(char),
    /// Backspace (DEL or BS).
    Backspace,
    /// The cursor moving left.
    Left,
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
            b"\x1b[C" | b"\x1bOC" | b"\x1b[1;1C" => Key::Right,
            b"\x1b[D" | b"\x1bOD" | b"\x1b[1;1D" => Key::Left,
            _ if bytes.starts_with(b"\x1b[") && bytes.ends_with(b"u") => parse_csi_u(bytes),
            _ => parse_plain_char(bytes),
        }
    }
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
/// - `\x1b[127u`, `\x1b[8u`, `\x1b[127;1u` -> `Key::Backspace`
/// - `\x1b[<cp>u` or `\x1b[<cp>;1u` -> unmodified printable char
/// - `\x1b[<cp>:<shifted>;2u` -> Shift-only printable char (using `<shifted>`)
///
/// Sequences with Ctrl/Alt/Super modifiers or release events (`:3`) return `Other`.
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
    if mods == 1 && (base == 127 || base == 8) {
        return Key::Backspace;
    }
    let codepoint = match mods {
        1 => base,
        2 => shifted.unwrap_or(0),
        _ => return Key::Other,
    };
    char::from_u32(codepoint).filter(|&c| is_narrow_printable(c)).map_or(Key::Other, Key::Char)
}

/// Returns the modifier bitmask+1 (`1` = none, `2` = Shift) if this is a press
/// or repeat event with at most Shift held; `None` for releases or other modifiers.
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
    (mods == 1 || mods == 2).then_some(mods)
}

/// Whether `c` is printable and surely one cell wide: ASCII, and the
/// Latin, Greek and Cyrillic letters (no combining marks). Wider or
/// zero-width characters, whose cells the program might count otherwise,
/// are never guessed.
fn is_narrow_printable(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{A0}'..='\u{2FF}' | '\u{370}'..='\u{482}' | '\u{48A}'..='\u{52F}')
}
