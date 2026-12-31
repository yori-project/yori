//! JSON with each value's place in the text: what a layout is read from.
//! Nothing here goes further into a value than it is asked to, so what a
//! stranger's file nests costs nothing until it is wanted.

use serde::de::{Deserialize, Deserializer, Error as _, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::fmt;
use std::ops::Range;

/// The longest number, word or small object a field has.
const LONGEST_FIELD: usize = 4096;

/// A value as it stands in the text.
#[derive(Clone, Copy)]
pub(super) struct Value<'t>(&'t RawValue);

/// Text that isn't JSON: why, and where.
#[derive(Debug)]
pub(super) struct NotJson {
    pub(super) why: String,
    pub(super) line: usize,
    pub(super) column: usize,
}

impl<'t> Value<'t> {
    /// All of `text`, which is JSON throughout.
    pub(super) fn all_of(text: &'t str) -> Result<Value<'t>, NotJson> {
        serde_json::from_str(text).map(Value).map_err(|e| {
            let why = e.to_string();
            let place = format!(" at line {} column {}", e.line(), e.column());
            let why = why.strip_suffix(&place).unwrap_or(&why).to_string();
            let line = e.line().max(1);
            let source = text.split('\n').nth(line - 1).unwrap_or_default();
            // serde_json can point at the first byte of a multibyte character.
            let column = source.char_indices().take_while(|&(byte, _)| byte < e.column()).count().max(1);
            NotJson { why, line, column }
        })
    }

    /// As it is written.
    pub(super) fn written(self) -> &'t str {
        self.0.get()
    }

    /// Which bytes of `text`, which it is a part of, it is.
    pub(super) fn range_in(self, text: &str) -> Range<usize> {
        let at = (self.written().as_ptr() as usize).saturating_sub(text.as_ptr() as usize).min(text.len());
        at..(at + self.written().len()).min(text.len())
    }

    /// Its line and column in `text`, which it is a part of: from 1, the
    /// column in characters.
    pub(super) fn place_in(self, text: &str) -> (usize, usize) {
        let before = &text[..self.range_in(text).start];
        let line_start = before.rfind('\n').map_or(0, |end| end + 1);
        (before.matches('\n').count() + 1, before[line_start..].chars().count() + 1)
    }

    pub(super) fn number(self) -> Option<f64> {
        let is_number = self.written().starts_with(|c: char| c == '-' || c.is_ascii_digit());
        (is_number && self.is_short()).then(|| serde_json::from_str(self.written()).ok())?
    }

    pub(super) fn word(self) -> Option<String> {
        self.is_short().then(|| serde_json::from_str(self.written()).ok())?
    }

    pub(super) fn switch(self) -> Option<bool> {
        match self.written() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    pub(super) fn is_text(self) -> bool {
        self.written().starts_with('"')
    }

    /// Its values, if it is a list.
    pub(super) fn list(self) -> Option<Vec<Value<'t>>> {
        let list: Vec<&RawValue> = serde_json::from_str(self.written()).ok()?;
        Some(list.into_iter().map(Value).collect())
    }

    /// Its fields in the order they stand, if it is an object.
    pub(super) fn fields(self) -> Option<Vec<(String, Value<'t>)>> {
        let Fields(fields) = serde_json::from_str(self.written()).ok()?;
        Some(fields)
    }

    /// The value of its field `name`, if it has one.
    pub(super) fn field(self, name: &str) -> Option<Value<'t>> {
        self.fields()?.into_iter().find_map(|(field, value)| (field == name).then_some(value))
    }

    /// The value of its one field, if that is `name`.
    pub(super) fn only(self, name: &str) -> Option<Value<'t>> {
        let fields = self.is_short().then(|| self.fields())??;
        match fields.as_slice() {
            [(field, value)] if field == name => Some(*value),
            _ => None,
        }
    }

    /// Follow only the containers enclosing an erroneous value. Their
    /// raw slices all borrow the same source, even for repeated literals.
    pub(super) fn path_to(mut self, target: Value, mut path: String) -> String {
        let pointer = target.written().as_ptr();
        let contains = |value: Value| value.written().as_bytes().as_ptr_range().contains(&pointer);
        while self.written().as_ptr() != pointer {
            if let Some(entries) = self.list() {
                let Some((index, next)) = entries.into_iter().enumerate().find(|(_, v)| contains(*v)) else { break };
                path.push_str(&format!("[{index}]"));
                self = next;
            } else if let Some(fields) = self.fields() {
                let Some((key, next)) = fields.into_iter().find(|(_, v)| contains(*v)) else { break };
                path.push('.');
                path.push_str(&super::shown_word(&key));
                self = next;
            } else {
                break;
            }
        }
        path
    }

    fn is_short(self) -> bool {
        self.written().len() <= LONGEST_FIELD
    }
}

struct Fields<'t>(Vec<(String, Value<'t>)>);

impl<'de: 't, 't> Deserialize<'de> for Fields<'t> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct InOrder;
        impl<'de> Visitor<'de> for InOrder {
            type Value = Fields<'de>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields<'de>, A::Error> {
                let mut fields = Vec::new();
                while let Some((name, value)) = map.next_entry::<String, &'de RawValue>().map_err(A::Error::custom)? {
                    fields.push((name, Value(value)));
                }
                Ok(Fields(fields))
            }
        }
        from.deserialize_map(InOrder)
    }
}
