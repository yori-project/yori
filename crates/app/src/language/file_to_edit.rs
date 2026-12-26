//! The file a person starts from to change a language's words: every text
//! they may change as Yori has it, its English beside it, all in comments.

use super::Tag;
use super::languages::{ENGLISH, Layer, name_in, shipped, yoris_own};
use super::messages::TEXTS;
use super::pack::{FontRegion, Form, Piece, Text};
use super::plural::Plurals;
use std::fmt::Write as _;

/// The text of a file for `tag`. It changes nothing until the `# ` is taken
/// off a line, and any text's line is then one Yori can use.
pub fn file_to_edit(tag: &Tag) -> String {
    let built_in = shipped(tag);
    let name = name_in(built_in.as_slice(), tag);
    let region = built_in.as_ref().and_then(|pack| pack.font_region).unwrap_or(FontRegion::None);
    let texts = built_in.map(|pack| Layer::new(tag, &pack).0.texts);
    let plurals = Plurals::of(tag);
    let mut file = notes(tag, &name);
    let _ = writeln!(file, "# name = {}\n# font_region = {}", quoted(&name), quoted(region.as_str()));
    let mut area = "";
    for (at, spec) in TEXTS.iter().enumerate().filter(|(_, spec)| !yoris_own(spec.name)) {
        let (its_area, key) = spec.name.split_once('.').expect("a text is in an area");
        if its_area != area {
            area = its_area;
            let _ = writeln!(file, "\n[{area}]");
        }
        let english = ENGLISH.texts[at].as_ref().expect("English has every text");
        if *tag != Tag::english() {
            let _ = writeln!(file, "# English: {}", line(english));
        }
        match texts.as_ref().and_then(|texts| texts[at].as_ref()) {
            Some(text) => writeln!(file, "# {key} = {}", line(text)),
            None => writeln!(file, "# {key} = {}", line(&fitted(english, &plurals))),
        }
        .expect("a String takes every line");
    }
    file
}

/// What the file says of itself.
fn notes(tag: &Tag, name: &str) -> String {
    let tag = tag.to_string();
    let language = if name == tag { tag } else { format!("{name} ({tag})") };
    format!(
        "# Yori in {language}. To change a text, take the \"# \" off its line and edit it.\n\
         # It shows as soon as the file is saved. Whatever is left as a comment stays\n\
         # as Yori has it. Keep each {{value}}: Yori puts something in its place.\n\n"
    )
}

/// `english` with only the forms a language that counts by `plurals` can use:
/// those it has, and without the number only one that stands for one number.
fn fitted(english: &Text, plurals: &Plurals) -> Text {
    let counts = |pieces: &[Piece]| Text::values(pieces).contains("count");
    let mut fitted = english.clone();
    fitted.forms.retain(|form, pieces| {
        *form == Form::Other || plurals.has(*form) && (counts(pieces) || plurals.is_one_number(*form))
    });
    fitted
}

/// `text` as a pack writes it, on one line.
fn line(text: &Text) -> String {
    if let [(Form::Other, pieces)] = text.forms.iter().collect::<Vec<_>>()[..] {
        return quoted(&written(pieces));
    }
    let form = |(form, pieces): (&Form, &Vec<Piece>)| format!("{} = {}", form.as_str(), quoted(&written(pieces)));
    format!("{{ {} }}", text.forms.iter().map(form).collect::<Vec<_>>().join(", "))
}

/// `pieces` as a pack writes them, before its quotes.
fn written(pieces: &[Piece]) -> String {
    let piece = |piece: &Piece| match piece {
        Piece::Words(words) => words.replace('{', "{{").replace('}', "}}"),
        Piece::Value { name, .. } => format!("{{{name}}}"),
    };
    pieces.iter().map(piece).collect()
}

/// `text` as TOML quotes it: a pack's texts hold no control characters.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests;
