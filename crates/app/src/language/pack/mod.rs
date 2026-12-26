//! A language pack's file, read into texts. The build script reads the
//! English pack with this same file, so it uses nothing else of the app's.

use std::collections::{BTreeMap, BTreeSet};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// The longest text, in characters.
pub const MAX_TEXT: usize = 2_000;
/// The longest language name, in characters.
pub const MAX_NAME: usize = 64;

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

impl FontRegion {
    const ALL: [FontRegion; 6] = {
        use FontRegion::*;
        [None, Japan, Korea, SimplifiedChinese, Taiwan, HongKong]
    };

    /// As a pack writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            FontRegion::None => "none",
            FontRegion::Japan => "JP",
            FontRegion::Korea => "KR",
            FontRegion::SimplifiedChinese => "SC",
            FontRegion::Taiwan => "TC",
            FontRegion::HongKong => "HK",
        }
    }
}

/// Something in a file that can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// Where, in bytes from the file's start.
    pub at: usize,
    /// The key it is about, with its area (`footer.connecting`).
    pub key: String,
    /// What's wrong with it.
    pub wrong: Wrong,
}

/// Why a key can't be used. `language/fault_words.rs` puts it into words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrong {
    /// Something other than text in quotes.
    NotText,
    /// In no area, and none itself.
    NotInArea,
    /// A language's name that is empty or longer than [`MAX_NAME`].
    NameLength,
    /// No region Yori knows.
    FontRegion,
    /// A character that draws nothing.
    Unseen(char),
    /// Nothing to read.
    Empty,
    /// Longer than [`MAX_TEXT`].
    TooLong,
    /// Not a text of Yori's.
    NotATextOfOurs,
    /// One only a pack built in can say.
    YorisOwn,
    /// Its forms.
    Forms(WrongForms),
    /// The values it puts in.
    Values(WrongValues),
}

/// Why a text's forms can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrongForms {
    /// The one named isn't text in quotes.
    NotText(String),
    /// None for `other`.
    NoOther,
    /// One of this name, which there isn't.
    NoSuch(String),
    /// No count to choose one by.
    WithoutCount,
}

/// Why the values a text puts in can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrongValues {
    /// A `{` or `}` that is neither a value's nor doubled.
    LoneBrace,
    /// A place that can't be a value's name.
    BadName(String),
    /// One the English doesn't have.
    Unknown(String),
    /// One of the English's is left out.
    LeftOut(String),
}

impl Fault {
    /// Its line in `text`, the file it is in.
    pub fn line(&self, text: &str) -> usize {
        line_of(self.at, text)
    }
}

/// The line `at`, in bytes from `text`'s start, is on.
pub fn line_of(at: usize, text: &str) -> usize {
    text[..at].matches('\n').count() + 1
}

/// One text: a form for each way the language counts, or only `Other`.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// Where it is, in bytes from the file's start.
    pub at: usize,
    /// Its forms; always one for [`Form::Other`].
    pub forms: BTreeMap<Form, Vec<Piece>>,
}

impl Text {
    /// Whether `other` has the same words, wherever each is in its file, and
    /// whether or not it declares which values are messages: only the English
    /// built in does.
    pub(super) fn says_as(&self, other: Option<&Text>) -> bool {
        other.is_some_and(|other| self.said().eq(other.said()))
    }

    /// Each form's words and values, by whether each is a value.
    fn said(&self) -> impl Iterator<Item = (Form, bool, &str)> {
        let pieces = self.forms.iter().flat_map(|(form, pieces)| pieces.iter().map(move |piece| (*form, piece)));
        pieces.map(|(form, piece)| match piece {
            Piece::Words(words) => (form, false, words.as_str()),
            Piece::Value { name, .. } => (form, true, name.as_str()),
        })
    }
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

impl Form {
    const ALL: [Form; 6] = [Form::Zero, Form::One, Form::Two, Form::Few, Form::Many, Form::Other];

    /// As a pack writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Form::Zero => "zero",
            Form::One => "one",
            Form::Two => "two",
            Form::Few => "few",
            Form::Many => "many",
            Form::Other => "other",
        }
    }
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
            ("name" | "font_region", _) => Err(Wrong::NotText),
            (area, DeValue::Table(texts)) => {
                read_area(area, texts, &mut pack);
                Ok(())
            }
            _ => Err(Wrong::NotInArea),
        };
        pack.faults.extend(read.err().map(|wrong| Fault { at, key: key.get_ref().to_string(), wrong }));
    }
    pack.faults.sort_by_key(|fault| fault.at);
    Ok(pack)
}

fn language_name(name: &str) -> Result<String, Wrong> {
    check_characters(name)?;
    let trimmed = name.trim();
    if is_blank(trimmed) || trimmed.chars().count() > MAX_NAME {
        return Err(Wrong::NameLength);
    }
    Ok(trimmed.to_string())
}

fn font_region(region: &str) -> Result<FontRegion, Wrong> {
    FontRegion::ALL.into_iter().find(|known| known.as_str() == region).ok_or(Wrong::FontRegion)
}

fn read_area(area: &str, texts: &DeTable<'_>, pack: &mut Pack) {
    for (key, value) in texts {
        let name = format!("{area}.{}", key.get_ref());
        let at = key.span().start;
        match forms(value) {
            Ok(forms) => {
                pack.texts.insert(name, Text { at, forms });
            }
            Err(wrong) => pack.faults.push(Fault { at, key: name, wrong }),
        }
    }
}

fn forms(value: &Spanned<DeValue<'_>>) -> Result<BTreeMap<Form, Vec<Piece>>, Wrong> {
    match value.get_ref() {
        DeValue::String(text) => Ok(BTreeMap::from([(Form::Other, pieces(text)?)])),
        DeValue::Table(table) => {
            let mut forms = BTreeMap::new();
            for (key, value) in table {
                let form = form(key.get_ref())?;
                let DeValue::String(text) = value.get_ref() else {
                    return Err(Wrong::Forms(WrongForms::NotText(key.get_ref().to_string())));
                };
                forms.insert(form, pieces(text)?);
            }
            if !forms.contains_key(&Form::Other) {
                return Err(Wrong::Forms(WrongForms::NoOther));
            }
            Ok(forms)
        }
        _ => Err(Wrong::NotText),
    }
}

fn form(name: &str) -> Result<Form, Wrong> {
    let known = Form::ALL.into_iter().find(|form| form.as_str() == name);
    known.ok_or_else(|| Wrong::Forms(WrongForms::NoSuch(name.to_string())))
}

/// `text` cut into its words and its values' places.
fn pieces(text: &str) -> Result<Vec<Piece>, Wrong> {
    check_characters(text)?;
    if is_blank(text) {
        return Err(Wrong::Empty);
    }
    if text.chars().count() > MAX_TEXT {
        return Err(Wrong::TooLong);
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
        let end = rest.find('}').filter(|_| brace == "{").ok_or(Wrong::Values(WrongValues::LoneBrace))?;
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

fn value(inside: &str) -> Result<Piece, Wrong> {
    let (name, message) = match inside.strip_suffix(":message") {
        Some(name) => (name, true),
        None => (inside, false),
    };
    let named = name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !named {
        return Err(Wrong::Values(WrongValues::BadName(inside.to_string())));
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
fn check_characters(text: &str) -> Result<(), Wrong> {
    match text.chars().find(|c| c.is_control() || draws_nothing(*c)) {
        Some(c) => Err(Wrong::Unseen(c)),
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
