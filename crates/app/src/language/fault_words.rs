//! What can't be used in a language file, in words. The build script reads
//! packs too, before there are messages, so the words are kept apart from
//! the reading.

use super::messages::config as says;
use super::pack::{Fault, MAX_NAME, MAX_TEXT, Wrong, WrongForms, WrongValues, readable};
use super::{Message, Said, Theirs};

impl Fault {
    /// What's wrong, naming the key.
    pub fn said(&self) -> Said {
        let key = quoted(&self.key);
        let message: Message = match &self.wrong {
            Wrong::NotText => says::not_text(key),
            Wrong::NotInArea => says::not_in_area(key),
            Wrong::NameLength => says::name_length(key, Theirs::number(MAX_NAME)),
            Wrong::FontRegion => {
                says::one_of(key, Theirs::code("\"JP\", \"KR\", \"SC\", \"TC\", \"HK\""), Theirs::code("\"none\""))
            }
            Wrong::Unseen(c) => says::unseen(key, Theirs::code(format!("U+{:04X}", u32::from(*c)))),
            Wrong::Empty => says::empty(key),
            Wrong::TooLong => says::too_long(key, Theirs::number(MAX_TEXT)),
            Wrong::NotATextOfOurs => says::not_ours(key),
            Wrong::YorisOwn => says::yoris_own(key),
            Wrong::Forms(wrong) => forms_said(&self.key, wrong),
            Wrong::Values(wrong) => values_said(key, wrong),
        };
        message.into()
    }
}

fn forms_said(text: &str, wrong: &WrongForms) -> Message {
    let key = quoted(text);
    match wrong {
        WrongForms::NotText(form) => says::not_text(quoted(&format!("{text}.{form}"))),
        WrongForms::NoOther => says::no_other_form(key),
        WrongForms::NoSuch(form) => says::no_such_form(key, quoted(form)),
        WrongForms::WithoutCount => says::forms_without_count(key),
    }
}

fn values_said(key: Theirs, wrong: &WrongValues) -> Message {
    match wrong {
        WrongValues::LoneBrace => says::lone_brace(key),
        WrongValues::BadName(value) => says::value_name(key, place_of(value)),
        WrongValues::Unknown(value) => says::unknown_value(key, place_of(value)),
        WrongValues::LeftOut(value) => says::leaves_out(key, place_of(value)),
    }
}

/// What the file holds, fit to show.
fn quoted(words: &str) -> Theirs {
    Theirs::code(readable(words))
}

/// A value's place as the file writes it: `{who}`.
fn place_of(value: &str) -> Theirs {
    quoted(&format!("{{{value}}}"))
}
