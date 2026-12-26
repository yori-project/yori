//! A language's tag (`ja`, `pt-BR`).

use icu_locale_core::LanguageIdentifier;
use std::fmt;

/// A language tag in its usual form.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tag(LanguageIdentifier);

impl Tag {
    /// The tag `text` is, written in its usual form (`pt-BR`, never `pt-br`).
    pub fn parse(text: &str) -> Option<Tag> {
        let id: LanguageIdentifier = text.parse().ok()?;
        (id.to_string() == text && !id.language.is_unknown()).then_some(Tag(id))
    }

    /// English: the default, and what every other language falls back to.
    pub fn english() -> Tag {
        Tag(icu_locale_core::langid!("en"))
    }

    pub(super) fn id(&self) -> &LanguageIdentifier {
        &self.0
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
