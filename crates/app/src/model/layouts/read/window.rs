//! A word from a later version costs just the field it occurs in.
use super::super::window::{BAR, BEHIND, FALLBACK, WindowKind, WindowRequest};
use super::{NodeFields, NoticeOf, Read, Reader, Value, says};

impl<'t> Reader<'t> {
    pub(super) fn window(&mut self, value: Option<Value<'t>>) -> Read<WindowRequest> {
        let Some(value) = value else { return Ok(WindowRequest::default()) };
        let mut fields = self.open(value, "window")?;
        let behind = self.window_field(&mut fields, "behind", &BEHIND)?;
        let bar = self.window_field(&mut fields, "title-bar", &BAR)?;
        let fallback = self.window_field(&mut fields, "if-no-blur", &FALLBACK)?;
        for (key, value) in fields.left {
            self.notice(value, NoticeOf::Field(key));
        }
        Ok(WindowRequest { kind: WindowKind { behind, bar }, fallback })
    }

    fn window_field<T: Copy + Default>(
        &mut self,
        fields: &mut NodeFields,
        name: &'static str,
        words: &[(&str, T)],
    ) -> Read<T> {
        let Some(value) = fields.take(name) else { return Ok(T::default()) };
        let word = value.word().ok_or_else(|| fields.wrong(name, value, says::takes_text))?;
        if let Some((_, known)) = words.iter().find(|(key, _)| *key == word) {
            return Ok(*known);
        }
        self.notice(value, NoticeOf::Word(word));
        Ok(T::default())
    }
}
