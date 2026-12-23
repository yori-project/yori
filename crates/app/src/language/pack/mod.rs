//! A language pack's file, read into texts. The build script reads the
//! English pack with this same file, so it uses nothing else of the app's.

use std::collections::{BTreeMap, BTreeSet};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// The longest text, in characters.
const MAX_TEXT: usize = 2_000;
/// The longest language name, in characters.
const MAX_NAME: usize = 64;

/// A pack's file, read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pack {
    /// The language's name in itself.
    pub name: Option<String>,
    /// Whose forms of shared Chinese characters it is written with.
    pub font_region: Option<FontRegion>,
    /// Its texts, by area and key (`footer.connecting`).
    pub texts: BTreeMap<String, Text>,
    /// What in it can't be used, in the file's order.
    pub faults: Vec<Fault>,
}

/// Whose forms of shared Chinese characters a language is written with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontRegion {
    /// None of them.
    None,
    /// Japan's.
    Japan,
    /// Korea's.
    Korea,
    /// Simplified Chinese.
    SimplifiedChinese,
    /// Taiwan's.
    Taiwan,
    /// Hong Kong's.
    HongKong,
}

/// Something in a file that can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// Where, in bytes from the file's start.
    pub at: usize,
    /// What's wrong.
    pub what: String,
}

impl Fault {
    /// Its line in `text`, the file it is in.
    pub fn line(&self, text: &str) -> usize {
        text[..self.at].matches('\n').count() + 1
    }
}

/// One text: a form for each way the language counts, or only `Other`.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// Where it is, in bytes from the file's start.
    pub at: usize,
    /// Its forms; always one for [`Form::Other`].
    pub forms: BTreeMap<Form, Vec<Piece>>,
}

/// Unicode's plural categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs, reason = "Unicode's own names")]
pub enum Form {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

/// A piece of a text.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// Its own words.
    Words(String),
    /// A value's place.
    Value {
        /// The value's name.
        name: String,
        /// Declared as another message (`{why:message}`).
        message: bool,
    },
}

/// Read a pack: what can be used of it and what can't, or why it isn't TOML.
pub fn read(text: &str) -> Result<Pack, toml::de::Error> {
    let file = DeTable::parse(text)?;
    let mut pack = Pack::default();
    for (key, value) in file.get_ref() {
        let at = key.span().start;
        let read = match (key.get_ref().as_ref(), value.get_ref()) {
            ("name", DeValue::String(name)) => language_name(name).map(|name| pack.name = Some(name)),
            ("font_region", DeValue::String(region)) => font_region(region).map(|r| pack.font_region = Some(r)),
            ("name" | "font_region", _) => Err(format!("`{}` should be text in quotes", key.get_ref())),
            (area, DeValue::Table(texts)) => {
                read_area(area, texts, &mut pack);
                Ok(())
            }
            (other, _) => Err(format!("`{other}` should be in an area, such as [footer]")),
        };
        pack.faults.extend(read.err().map(|what| Fault { at, what }));
    }
    pack.faults.sort_by_key(|fault| fault.at);
    Ok(pack)
}

fn language_name(name: &str) -> Result<String, String> {
    check_characters(name)?;
    let trimmed = name.trim();
    if is_blank(trimmed) || trimmed.chars().count() > MAX_NAME {
        return Err(format!("`name` should be 1 to {MAX_NAME} characters"));
    }
    Ok(trimmed.to_string())
}

fn font_region(region: &str) -> Result<FontRegion, String> {
    Ok(match region {
        "none" => FontRegion::None,
        "JP" => FontRegion::Japan,
        "KR" => FontRegion::Korea,
        "SC" => FontRegion::SimplifiedChinese,
        "TC" => FontRegion::Taiwan,
        "HK" => FontRegion::HongKong,
        _ => return Err("`font_region` should be \"JP\", \"KR\", \"SC\", \"TC\", \"HK\" or \"none\"".into()),
    })
}

fn read_area(area: &str, texts: &DeTable<'_>, pack: &mut Pack) {
    for (key, value) in texts {
        let name = format!("{area}.{}", key.get_ref());
        let at = key.span().start;
        match forms(value) {
            Ok(forms) => {
                pack.texts.insert(name, Text { at, forms });
            }
            Err(why) => pack.faults.push(Fault { at, what: format!("`{name}` {why}") }),
        }
    }
}

fn forms(value: &Spanned<DeValue<'_>>) -> Result<BTreeMap<Form, Vec<Piece>>, String> {
    match value.get_ref() {
        DeValue::String(text) => Ok(BTreeMap::from([(Form::Other, pieces(text)?)])),
        DeValue::Table(table) => {
            let mut forms = BTreeMap::new();
            for (key, value) in table {
                let form = form(key.get_ref())?;
                let DeValue::String(text) = value.get_ref() else {
                    return Err(format!("needs text in quotes for `{}`", key.get_ref()));
                };
                forms.insert(form, pieces(text)?);
            }
            if !forms.contains_key(&Form::Other) {
                return Err("needs a form for `other`".into());
            }
            Ok(forms)
        }
        _ => Err("should be text in quotes".into()),
    }
}

fn form(name: &str) -> Result<Form, String> {
    Ok(match name {
        "zero" => Form::Zero,
        "one" => Form::One,
        "two" => Form::Two,
        "few" => Form::Few,
        "many" => Form::Many,
        "other" => Form::Other,
        _ => return Err(format!("has a form `{name}`: forms are zero, one, two, few, many and other")),
    })
}

/// `text` cut into its words and its values' places.
fn pieces(text: &str) -> Result<Vec<Piece>, String> {
    check_characters(text)?;
    if is_blank(text) {
        return Err("is empty".into());
    }
    if text.chars().count() > MAX_TEXT {
        return Err(format!("is over {MAX_TEXT} characters"));
    }
    let mut pieces = Vec::new();
    let mut words = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        words.push_str(&rest[..at]);
        let brace = &rest[at..=at];
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix(brace) {
            words.push_str(brace);
            rest = after;
            continue;
        }
        let end =
            rest.find('}').filter(|_| brace == "{").ok_or("has a brace on its own: write `{{` or `}}` for one")?;
        if !words.is_empty() {
            pieces.push(Piece::Words(std::mem::take(&mut words)));
        }
        pieces.push(value(&rest[..end])?);
        rest = &rest[end + 1..];
    }
    words.push_str(rest);
    if !words.is_empty() {
        pieces.push(Piece::Words(words));
    }
    Ok(pieces)
}

fn value(inside: &str) -> Result<Piece, String> {
    let (name, message) = match inside.strip_suffix(":message") {
        Some(name) => (name, true),
        None => (inside, false),
    };
    let named = name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !named {
        return Err(format!("has `{{{inside}}}`: a value's name is lower-case letters, digits and underscores"));
    }
    Ok(Piece::Value { name: name.to_string(), message })
}

/// Whether `text` draws nothing: the joiners only join what is around them.
fn is_blank(text: &str) -> bool {
    text.chars().all(|c| c.is_whitespace() || matches!(c, '\u{200C}' | '\u{200D}'))
}

/// The most of a problem said, in characters.
const MAX_PROBLEM: usize = 200;

/// `problem`, which may quote a file, fit to show: not too long, and nothing
/// unseen in it.
pub fn readable(problem: &str) -> String {
    let seen = |c: char| if c.is_control() || draws_nothing(c) { char::REPLACEMENT_CHARACTER } else { c };
    let mut said: String = problem.chars().take(MAX_PROBLEM).map(seen).collect();
    if problem.chars().nth(MAX_PROBLEM).is_some() {
        said.push('…');
    }
    said
}

/// Refuse characters that draw nothing or turn the text around them: a pack
/// must read on screen as it does in its file.
fn check_characters(text: &str) -> Result<(), String> {
    match text.chars().find(|c| c.is_control() || draws_nothing(*c)) {
        Some(c) => Err(format!("holds a character that can't be seen (U+{:04X})", u32::from(c))),
        None => Ok(()),
    }
}

/// Unicode's default-ignorable characters, but for the two joiners (U+200C
/// and U+200D), which some scripts are written with.
fn draws_nothing(c: char) -> bool {
    matches!(u32::from(c),
        0x00AD | 0x034F | 0x061C | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x200B
        | 0x200E..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF
        | 0xFFA0 | 0xFFF0..=0xFFF8 | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF)
}

impl Text {
    /// The values `form` puts in, by name.
    pub fn values(form: &[Piece]) -> BTreeSet<&str> {
        form.iter()
            .filter_map(|piece| match piece {
                Piece::Value { name, .. } => Some(name.as_str()),
                Piece::Words(_) => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
