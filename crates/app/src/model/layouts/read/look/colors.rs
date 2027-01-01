//! Layout colours use the theme reader's names and list lengths.
use super::{ColorRef, NodeFields, NoticeOf, Read, Reading, Theirs, Value, named, says};
use crate::model::look::colours::assign::{Assignment, Changes};
use crate::model::theme_choice::ThemeChoice;

impl<'t> Reading<'_, 't> {
    pub(super) fn choice(&mut self, root: &mut NodeFields<'t>) -> Read<Option<ThemeChoice>> {
        let Some(v) = root.take("theme") else { return Ok(None) };
        let Some(v) = self.variant(v)? else { return Ok(None) };
        ThemeChoice::parse(&self.word(v)?).map(Some).ok_or_else(|| self.invalid(v, says::takes_text()))
    }

    pub(super) fn changes(&mut self, root: &mut NodeFields<'t>) -> Read<Changes> {
        let Some(v) = root.take("colors") else { return Ok(Changes::default()) };
        let fields = self.open(v)?.left;
        let mut changes = Vec::new();
        for (name, value) in &fields {
            if let Some(change) = self.assignment(name, *value)? {
                changes.push(change)
            }
        }

        Changes::ordered(changes).map_err(|name| {
            let at = fields.iter().find(|(k, _)| k == &name).map_or(v, |(_, at)| *at);
            self.invalid(at, says::takes_no_cycle(Theirs::code(name)))
        })
    }

    fn assignment(&mut self, name: &str, v: Value<'t>) -> Read<Option<Assignment>> {
        let Some(entries) = self.entries(name, v)? else { return Ok(None) };
        let count = entries.len();
        let mut colors = Vec::new();
        for entry in entries {
            if let Some(mut c) = self.colour(entry)? {
                // Resolve aliases before ordering so cycles through the regional palette count too.
                if let (Some(region), ColorRef::Named(reference)) = (self.palette, &mut c.value)
                    && reference != name
                    && let Some(key) = reference.strip_prefix("ui.")
                {
                    *reference = format!("{region}.{key}");
                }
                colors.push(c)
            }
        }
        Ok((colors.len() == count).then(|| Assignment { name: name.into(), colors }))
    }

    fn entries(&mut self, name: &str, v: Value<'t>) -> Read<Option<Vec<Value<'t>>>> {
        let Some(value) = self.variant(v)? else { return Ok(None) };
        let entries = match name {
            "look.palette" => value.list().filter(|c| matches!(c.len(), 16 | 256)),
            "members.colours" | "members.dulled" | "members.text" => {
                value.list().filter(|c| c.len() == crate::model::presence::COLOURS)
            }
            _ if named(&mut self.theme, name).is_some() => Some(vec![value]),
            _ => {
                self.notice(v, NoticeOf::Colour(name.into()));
                return Ok(None);
            }
        }
        .ok_or_else(|| self.invalid(value, says::takes_palette()))?;
        Ok(Some(entries))
    }
}
