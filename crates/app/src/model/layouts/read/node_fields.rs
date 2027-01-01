//! A node's fields as they are taken one by one, and what is wrong with them.

use super::super::json::Value;
use super::super::{At, Mistake, Wrong};
use super::{BLOCKS, Block, Read};
use crate::language::Message;
use crate::language::messages::layouts as says;
use std::collections::HashSet;

/// Every field a layout knows, on a node or in an entry of its `narrow`.
pub(in super::super) const KNOWN: &[&str] = &[
    "type",
    "id",
    "size",
    "min",
    "max",
    "gap",
    "padding",
    "hidden",
    "drag-edge",
    "if-no-room",
    "priority",
    "narrow",
    "floats",
    "children",
    "head",
    "bar",
    "drop-order",
    "pieces",
    "card",
    "first",
    "switcher",
    "folders",
    "lists",
    "shows",
    "width",
    "height",
    "at",
    "x",
    "y",
    "folded",
    "note",
];

/// The fields of an object in the file that weren't taken yet.
pub(super) struct NodeFields<'t> {
    text: &'t str,
    pub(super) whole: Value<'t>,
    path: String,
    pub(in crate::model::layouts::read) left: Vec<(String, Value<'t>)>,
    /// What the node they are of is called, when that is known: its name, or
    /// its type.
    name: Option<String>,
    has_own_id: bool,
    kind: Option<Block>,
}

impl<'t> NodeFields<'t> {
    /// Those of `whole`, each given once.
    pub(super) fn of(whole: Value<'t>, text: &'t str, path: &str) -> Read<NodeFields<'t>> {
        let mut fields =
            NodeFields { text, whole, path: path.into(), left: Vec::new(), name: None, has_own_id: false, kind: None };
        fields.left = whole.fields().ok_or_else(|| fields.mistake(Wrong::not_an_object()))?;
        let mut names = HashSet::new();
        match fields.left.iter().find(|(name, _)| !names.insert(name.as_str())) {
            Some((twice, value)) => Err(fields.mistake_at(*value, path.to_string(), Wrong::twice(twice))),
            None => Ok(fields),
        }
    }

    /// They are of an entry of `node`: a mistake in them is said of it.
    pub(super) fn about(mut self, node: &NodeFields<'t>) -> NodeFields<'t> {
        (self.name, self.kind) = (node.name.clone(), node.kind);
        self
    }

    /// The node is called `name`: its own, or its type.
    pub(super) fn called(&mut self, name: String) {
        self.name = Some(name);
    }

    pub(super) fn has_own_id(&mut self) {
        self.has_own_id = true;
    }

    /// The name the file gives it; empty where it gives none.
    pub(super) fn own_id(&self) -> &str {
        self.name.as_deref().filter(|_| self.has_own_id).unwrap_or_default()
    }

    pub(super) fn name(&self) -> String {
        self.name.clone().unwrap_or_default()
    }

    /// The block it is, if it is one.
    pub(super) fn kind(&self) -> Option<Block> {
        self.kind
    }

    pub(super) fn take(&mut self, field: &str) -> Option<Value<'t>> {
        let at = self.left.iter().position(|(name, _)| name == field)?;
        let (_, value) = self.left.remove(at);
        if field == "type" {
            self.kind = value.word().and_then(|word| BLOCKS.into_iter().find(|block| block.as_str() == word));
        }
        Some(value)
    }

    /// `field` as `reading` reads it, if it is there.
    pub(super) fn read<T>(
        &mut self,
        field: &'static str,
        takes: impl Fn() -> Message,
        reading: impl FnOnce(Value<'t>) -> Option<T>,
    ) -> Read<Option<T>> {
        let Some(value) = self.take(field) else { return Ok(None) };
        reading(value).map(Some).ok_or_else(|| self.wrong(field, value, takes))
    }

    /// `field`, which is for people or editors: only that it is text.
    pub(super) fn passed_over_text(&mut self, field: &'static str) -> Read<()> {
        self.read(field, says::takes_text, |value| value.is_text().then_some(())).map(drop)
    }

    /// What is left, none of it a field that means something elsewhere.
    pub(super) fn left(self) -> Read<Vec<(String, Value<'t>)>> {
        for (name, value) in &self.left {
            if let Some(field) = KNOWN.iter().find(|known| *known == name) {
                let wrong = Wrong::means_nothing(field, &self.name());
                return Err(self.mistake_at(*value, self.path_of(field), wrong));
            }
        }
        Ok(self.left)
    }

    /// That nothing is left: these are all known.
    pub(super) fn nothing_left(self, takes: impl Fn() -> Message) -> Read<()> {
        match self.left.first() {
            None => Ok(()),
            Some(_) => Err(self.wrong("narrow", self.whole, takes)),
        }
    }

    /// The place of `field` in the file.
    pub(super) fn path_of(&self, field: &str) -> String {
        if self.path.is_empty() { field.into() } else { format!("{}.{field}", self.path) }
    }

    pub(super) fn missing(&self, field: &'static str) -> Mistake {
        self.mistake(Wrong::missing(field))
    }

    /// `value` isn't what `field` takes.
    pub(super) fn wrong(&self, field: &'static str, value: Value, takes: impl Fn() -> Message) -> Mistake {
        let path = if value.written().as_ptr() == self.whole.written().as_ptr() {
            self.path.clone()
        } else {
            self.path_of(field)
        };
        self.mistake_at(value, path, Wrong::value(field, self.name.as_deref(), value.written(), takes()))
    }

    /// `wrong`, about them all.
    pub(super) fn mistake(&self, wrong: Wrong) -> Mistake {
        self.mistake_at(self.whole, self.path.clone(), wrong)
    }

    fn mistake_at(&self, value: Value, path: String, wrong: Wrong) -> Mistake {
        let (line, column) = value.place_in(self.text);
        Mistake { wrong, at: Some(At { line, column, path }) }
    }
}
