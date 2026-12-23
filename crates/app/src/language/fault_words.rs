//! What can't be used in a language file, in words. The build script reads
//! packs too, before there are messages, so the words are kept apart from
//! the reading.

use super::messages::pack as says;
use super::pack::{Fault, MAX_NAME, MAX_TEXT, Wrong, readable};
use super::{Message, Said, Theirs};

impl Fault {
    /// What's wrong, naming the key.
    pub fn said(&self) -> Said {
        let key = quoted(&self.key);
        let message: Message = match &self.wrong {
            Wrong::NotText => says::not_text(key),
            Wrong::NotInArea => says::not_in_area(key),
            Wrong::NameLength => says::name_length(key, Theirs::number(MAX_NAME)),
            Wrong::FontRegion => says::font_region_is(key),
            Wrong::Unseen(c) => says::unseen(key, Theirs::code(format!("U+{:04X}", u32::from(*c)))),
            Wrong::FormNotText(form) => says::form_not_text(key, quoted(form)),
            Wrong::NoOtherForm => says::no_other_form(key),
            Wrong::NoSuchForm(form) => says::no_such_form(key, quoted(form)),
            Wrong::Empty => says::empty(key),
            Wrong::TooLong => says::too_long(key, Theirs::number(MAX_TEXT)),
            Wrong::LoneBrace => says::lone_brace(key),
            Wrong::ValueName(value) => says::value_name(key, place_of(value)),
            Wrong::NotATextOfOurs => says::not_ours(key),
            Wrong::FormsWithoutCount => says::forms_without_count(key),
            Wrong::UnknownValue(value) => says::unknown_value(key, place_of(value)),
            Wrong::LeavesOut(value) => says::leaves_out(key, place_of(value)),
        };
        message.into()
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
