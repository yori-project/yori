//! What a file's bytes become in the viewer: decoded, split into lines as
//! drawn, highlighted, and what the bar says about them.

use super::super::highlight::{self, Role, Span};
use super::image::{ImageDoc, decode_image};
use super::preview::Preview;
use super::svg::{RasterSide, SvgFonts};
use super::{BINARY_PROBE, HIGHLIGHT_MAX, MAX_LINE_CHARS, TAB_WIDTH};
use crate::language::messages::files;
use crate::language::{Message, Said, Theirs};
use std::path::Path;

/// How a file's text was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// UTF-8 (a byte-order mark dropped).
    Utf8,
    /// UTF-16, little-endian, with its byte-order mark.
    Utf16Le,
    /// UTF-16, big-endian, with its byte-order mark.
    Utf16Be,
    /// Not valid UTF-8: read as it, with U+FFFD for each bad sequence.
    NotUtf8,
}

impl Encoding {
    /// `state`'s word for it.
    pub fn word(self) -> &'static str {
        match self {
            Encoding::Utf8 => "utf-8",
            Encoding::Utf16Le => "utf-16le",
            Encoding::Utf16Be => "utf-16be",
            Encoding::NotUtf8 => "not-utf-8",
        }
    }
}

/// A file's text, ready to draw: its lines as shown, each with its
/// highlighted spans, and what the bar says about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    /// The file's whole size, in bytes.
    pub size: u64,
    /// It had more than was read (8 MiB): its first 8 MiB are shown.
    pub cut: bool,
    /// A NUL byte in its first 8 KiB: nothing is drawn.
    pub binary: bool,
    /// How its text was read.
    pub encoding: Encoding,
    /// Whether the file began with a UTF-8/UTF-16 byte-order mark.
    pub bom: bool,
    /// Lossless decoded text for editable files (`None` when binary, cut, or not valid UTF-8).
    pub raw: Option<String>,
    /// Its lines as drawn: tabs as spaces, control characters escaped,
    /// each at most [`MAX_LINE_CHARS`] characters.
    pub lines: Vec<String>,
    /// The lines cut in the view (past [`MAX_LINE_CHARS`]).
    pub long_lines: usize,
    /// Each line's highlighted spans (byte ranges of its text), empty
    /// when it isn't highlighted.
    pub spans: Vec<Vec<Span>>,
    /// The language it was highlighted as, if it was.
    pub language: Option<&'static str>,
    /// Why it isn't highlighted, when it is a language the viewer knows
    /// (`too big to highlight: over 1 MiB`).
    pub plain_why: Option<Said>,
    /// Decoded raster image (or refusal/decode error) when the file is a supported raster image.
    pub image: Option<Result<ImageDoc, Said>>,
    /// Its preview, when it is of a kind that has one.
    pub preview: Option<Preview>,
}

impl Doc {
    /// A file that isn't text: an image, decoded or not, or only binary.
    fn not_text(size: u64, cut: bool, image: Option<Result<ImageDoc, Said>>) -> Doc {
        Doc {
            size,
            cut,
            binary: true,
            encoding: Encoding::Utf8,
            bom: false,
            raw: None,
            lines: Vec::new(),
            long_lines: 0,
            spans: Vec::new(),
            language: None,
            plain_why: None,
            image,
            preview: None,
        }
    }

    /// Whether this document can be edited losslessly in the inline editor.
    pub fn is_editable(&self) -> bool {
        !self.binary && !self.cut && self.encoding != Encoding::NotUtf8 && self.raw.is_some()
    }

    /// Whether it is highlighted.
    pub fn highlighted(&self) -> bool {
        self.language.is_some()
    }

    /// What the viewer's bar says after the file's name, in order: binary
    /// and its size, cut and its size, not valid UTF-8, too big to
    /// highlight, long lines cut.
    pub fn notes(&self) -> Vec<Said> {
        let mut out: Vec<Said> = Vec::new();
        if self.binary {
            out.push(files::binary(size_words(self.size)).into());
            return out;
        }
        if self.cut {
            out.push(files::cut(size_words(self.size)).into());
        }
        if self.encoding == Encoding::NotUtf8 {
            out.push(files::not_utf8().into());
        }
        if let Some(why) = &self.plain_why {
            out.push(why.clone());
        }
        if self.long_lines > 0 {
            out.push(files::long_lines(self.long_lines as u64, Theirs::number(MAX_LINE_CHARS)).into());
        }
        out
    }
}

/// Why a file past [`HIGHLIGHT_MAX`] isn't highlighted.
pub fn too_big_to_highlight() -> Said {
    files::too_big_to_highlight(Theirs::number(HIGHLIGHT_MAX >> 20)).into()
}

/// A size in words: "2.3 MB", "40.0 MB", "812 bytes".
pub fn size_words(bytes: u64) -> Message {
    const KB: f64 = 1000.0;
    let b = bytes as f64;
    if bytes < 1000 {
        files::bytes(bytes)
    } else if b < KB * KB {
        files::kilobytes(one_place(b / KB))
    } else if b < KB * KB * KB {
        files::megabytes(one_place(b / (KB * KB)))
    } else {
        files::gigabytes(one_place(b / (KB * KB * KB)))
    }
}

/// `n` with one decimal, so a file's sizes before and after a change are told
/// apart.
fn one_place(n: f64) -> Theirs {
    Theirs::number(format!("{n:.1}"))
}

/// Make a file's bytes (`size` its whole size; `cut` if more weren't
/// read) into what the viewer draws, highlighting it as `path`'s
/// language if it is one the viewer knows and at most [`HIGHLIGHT_MAX`].
/// An SVG's text is drawn in `fonts`. Done off the window's thread (the
/// bridge's), so a big file never stalls a frame.
pub fn prepare(path: &Path, bytes: &[u8], size: u64, cut: bool, fonts: &SvgFonts) -> Doc {
    if let Some(image) = decode_image(path, bytes, size, cut) {
        return Doc::not_text(size, cut, Some(image));
    }
    if bytes[..bytes.len().min(BINARY_PROBE)].contains(&0) && !utf16_bom(bytes) {
        return Doc::not_text(size, cut, None);
    }
    let (text, encoding, bom) = decode_with_bom(bytes);
    let (lines, long_lines) = shown_lines(&text);
    // Half a file is no picture, and half a page may end inside anything.
    let preview = Preview::of(path).filter(|_| !cut).map(|kind| kind.render(&text, RasterSide::Natural, fonts));
    let raw = (!cut && encoding != Encoding::NotUtf8).then_some(text);
    let mut doc = Doc {
        size,
        cut,
        binary: false,
        encoding,
        bom,
        raw,
        lines,
        long_lines,
        spans: Vec::new(),
        language: None,
        plain_why: None,
        image: None,
        preview,
    };
    let Some(language) = highlight::language_of(path) else { return doc };
    if size > HIGHLIGHT_MAX {
        doc.plain_why = Some(too_big_to_highlight());
        return doc;
    }
    // Highlighted from the lines as shown, so every span is a range of
    // what is drawn (an escaped control character highlights as text).
    match highlight::highlight(language, &doc.lines) {
        Some(spans) => {
            doc.spans = spans;
            doc.language = Some(language.name());
        }
        None => doc.plain_why = Some(files::cant_highlight(Theirs::name(language.name())).into()),
    }
    doc
}

fn utf16_bom(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF])
}

/// Bytes as text: UTF-8 with its byte-order mark dropped; UTF-16
/// with a byte-order mark; anything else as UTF-8, U+FFFD for bad bytes.
pub fn decode(bytes: &[u8]) -> (String, Encoding) {
    let (text, encoding, _) = decode_with_bom(bytes);
    (text, encoding)
}

/// Same as [`decode`], also returning whether a byte-order mark was present.
pub fn decode_with_bom(bytes: &[u8]) -> (String, Encoding, bool) {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return match std::str::from_utf8(rest) {
            Ok(t) => (t.to_string(), Encoding::Utf8, true),
            Err(_) => (String::from_utf8_lossy(rest).into_owned(), Encoding::NotUtf8, true),
        };
    }
    for (bom, encoding) in [([0xFF, 0xFE], Encoding::Utf16Le), ([0xFE, 0xFF], Encoding::Utf16Be)] {
        if let Some(rest) = bytes.strip_prefix(&bom) {
            let units = rest.chunks(2).map(|c| {
                let pair = [c[0], *c.get(1).unwrap_or(&0)];
                if encoding == Encoding::Utf16Le { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) }
            });
            let text: String = char::decode_utf16(units).map(|c| c.unwrap_or('\u{FFFD}')).collect();
            return (text, encoding, true);
        }
    }
    match std::str::from_utf8(bytes) {
        Ok(t) => (t.to_string(), Encoding::Utf8, false),
        Err(_) => (String::from_utf8_lossy(bytes).into_owned(), Encoding::NotUtf8, false),
    }
}

/// The lines as drawn: split at `\n` (a `\r` before it dropped), tabs as
/// spaces to the next stop, every other control character escaped
/// (`\x1b`, `\x7f`, `\u{85}`), and each cut at [`MAX_LINE_CHARS`]
/// characters; and how many were cut.
pub fn shown_lines(text: &str) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut long = 0;
    let mut lines: Vec<&str> = text.split('\n').collect();
    // A file that ends with a newline has no empty line after it.
    if lines.len() > 1 && lines.last() == Some(&"") {
        lines.pop();
    }
    for line in lines {
        let (shown, cut) = shown_line(line.strip_suffix('\r').unwrap_or(line));
        if cut {
            long += 1;
        }
        out.push(shown);
    }
    (out, long)
}

/// One line as drawn, and whether it was cut (it then ends in `…`).
fn shown_line(line: &str) -> (String, bool) {
    let mut shown = String::with_capacity(line.len().min(MAX_LINE_CHARS + 8));
    let mut chars = 0;
    let mut cut = false;
    for c in line.chars() {
        if chars >= MAX_LINE_CHARS {
            cut = true;
            break;
        }
        match c {
            '\t' => {
                let n = TAB_WIDTH - chars % TAB_WIDTH;
                shown.extend(std::iter::repeat_n(' ', n));
                chars += n;
            }
            c if c.is_control() => {
                let escaped = escaped(c);
                chars += escaped.len();
                shown.push_str(&escaped);
            }
            c => {
                shown.push(c);
                chars += 1;
            }
        }
    }
    if cut {
        shown.push('…');
    }
    (shown, cut)
}

/// A control character escaped: `\x1b`, `\x7f`, `\u{85}`.
fn escaped(c: char) -> String {
    if (c as u32) < 0x100 { format!("\\x{:02x}", c as u32) } else { format!("\\u{{{:x}}}", c as u32) }
}

/// The colour role of each highlighted span, for `state` and tests.
pub fn roles_of(doc: &Doc, line: usize) -> Vec<(String, Role)> {
    let Some(text) = doc.lines.get(line) else { return Vec::new() };
    doc.spans
        .get(line)
        .map(|spans| spans.iter().filter_map(|s| Some((text.get(s.start..s.end)?.to_string(), s.role))).collect())
        .unwrap_or_default()
}
