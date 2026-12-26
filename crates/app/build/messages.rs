//! Makes `language::messages` from the English pack: the list of its texts,
//! and a function for each that takes its values.

#[path = "../src/language/pack/mod.rs"]
#[allow(dead_code, unreachable_pub, reason = "the app's own module, of which the build needs only the reading")]
mod pack;

use pack::{Form, Pack, Piece, Text};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

/// The English pack, from the crate's root.
const ENGLISH: &str = "languages/en.toml";

/// Write `messages.rs` into `out`.
pub fn generate(out: &Path) {
    println!("cargo::rerun-if-changed={ENGLISH}");
    let text = std::fs::read_to_string(ENGLISH).unwrap_or_else(|why| panic!("can't read {ENGLISH}: {why}"));
    let pack = pack::read(&text).unwrap_or_else(|why| panic!("{ENGLISH}: {why}"));
    if let Some(fault) = pack.faults.first() {
        panic!("{ENGLISH} line {}: {}", fault.line(&text), problem(fault));
    }
    if let Some((name, value, at)) = left_out(&pack) {
        let line = pack::line_of(at, &text);
        panic!("{ENGLISH} line {line}: a form of `{name}` leaves out `{{{value}}}`");
    }
    std::fs::write(out.join("messages.rs"), code(&pack)).expect("write the messages' code");
}

/// `fault` for whoever edits the English pack: there are no messages to say
/// it with until this has run.
fn problem(fault: &pack::Fault) -> String {
    format!("`{}`: {:?}", fault.key, fault.wrong)
}

/// A text with a form that leaves out a value its others have, that value and
/// where the text is. `one` is one thing in English, so it may leave out the
/// count.
fn left_out(pack: &Pack) -> Option<(&str, &str, usize)> {
    pack.texts.iter().find_map(|(name, text)| {
        let all: BTreeSet<&str> = text.forms.values().flat_map(|form| Text::values(form)).collect();
        let missing = text.forms.iter().find_map(|(form, pieces)| {
            let has = Text::values(pieces);
            all.iter().copied().find(|value| !has.contains(value) && !(*value == "count" && *form == Form::One))
        });
        missing.map(|value| (name.as_str(), value, text.at))
    })
}

/// What a value holds.
#[derive(Clone, Copy, PartialEq)]
enum Holds {
    Count,
    Theirs,
    Message,
}

/// One value of a text.
struct Value {
    name: String,
    holds: Holds,
}

fn code(pack: &Pack) -> String {
    let mut specs = String::new();
    let mut areas = String::new();
    let mut open = None;
    for (at, (name, text)) in pack.texts.iter().enumerate() {
        let values = values(name, &text.forms.values().map(Vec::as_slice).collect::<Vec<_>>());
        let listed: String = values.iter().map(|v| format!("{:?}, ", v.name)).collect();
        writeln!(specs, "    Spec {{ name: {name:?}, values: &[{listed}] }},").expect("a string takes it");
        let (area, key) = name.split_once('.').expect("a text is in an area");
        if open != Some(area) {
            let close = if open.is_some() { "}\n" } else { "" };
            write!(areas, "{close}/// The `{area}` texts.\npub mod {area} {{\n    use super::super::said::*;\n")
                .expect("a string takes it");
            open = Some(area);
        }
        areas.push_str(&function(at, key, &values, &english(text)));
    }
    format!(
        "use super::Spec;\n\n/// Every text, by name.\npub(crate) const TEXTS: &[Spec] = &[\n{specs}];\n\n{areas}}}\n"
    )
}

/// A text's values, in the order they come in it.
fn values(name: &str, forms: &[&[Piece]]) -> Vec<Value> {
    let mut values: Vec<Value> = Vec::new();
    for piece in forms.iter().rev().flat_map(|form| form.iter()) {
        let Piece::Value { name: value, message } = piece else { continue };
        let holds = match (value.as_str(), message) {
            ("count", false) => Holds::Count,
            ("count", true) => panic!("{ENGLISH}: `{name}`'s `{{count}}` is a number, not a message"),
            (_, true) => Holds::Message,
            (_, false) => Holds::Theirs,
        };
        match values.iter().find(|known| known.name == *value) {
            None => values.push(Value { name: value.clone(), holds }),
            Some(known) => assert!(known.holds == holds, "{ENGLISH}: `{name}` has two kinds of `{{{value}}}`"),
        }
    }
    values
}

/// The function that makes text `at`.
fn function(at: usize, key: &str, values: &[Value], english: &str) -> String {
    let (mut takes, mut gives) = (Vec::new(), Vec::new());
    for Value { name, holds } in values {
        let (kind, given) = match holds {
            Holds::Count => ("u64", format!("Value::Count({name})")),
            Holds::Message => ("impl Into<Said>", format!("Value::Said(Box::new({name}.into()))")),
            Holds::Theirs => ("Theirs", format!("Value::Said(Box::new({name}.into()))")),
        };
        takes.push(format!("{name}: {kind}"));
        gives.push(given);
    }
    format!(
        "\n    /// {english}\n    pub fn {key}({}) -> Message {{\n        Message::new({at}, vec![{}])\n    }}\n",
        takes.join(", "),
        gives.join(", ")
    )
}

/// A text as its function's documentation says it.
fn english(text: &Text) -> String {
    let words: String = text.forms[&Form::Other]
        .iter()
        .map(|piece| match piece {
            Piece::Words(words) => words.clone(),
            Piece::Value { name, .. } => format!("{{{name}}}"),
        })
        .collect();
    format!("`{}`", words.replace('`', "'"))
}
