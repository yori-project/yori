//! The languages there are to choose, as Settings and the quick start list
//! them. Each shows its tag beside its name, and whether a file of the
//! person's changes its words: such a file holds the words of trust
//! questions too, so it can't pass for a language Yori wrote.

use super::languages::{Layer, name_in, packs_of, shipped, shipped_tags};
use super::messages::settings;
use super::{Message, OwnPack, Tag, Theirs};

/// A language there is to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// Its tag, which `language` in `settings.toml` takes.
    pub tag: Tag,
    /// Its name in itself.
    name: String,
    /// Whether a file of the person's changes its words.
    own_file: bool,
}

impl Offer {
    /// What it is listed as.
    pub fn label(&self) -> Message {
        let (name, tag) = (Theirs::name(&self.name), Theirs::code(self.tag.to_string()));
        if self.own_file { settings::language_own(name, tag) } else { settings::language_named(name, tag) }
    }
}

/// Every language there is: those built in, then those only `own` has.
pub(super) fn offers(own: &[OwnPack]) -> Vec<Offer> {
    let added = own.iter().map(|own| &own.tag).filter(|tag| shipped(tag).is_none());
    shipped_tags()
        .chain(added)
        .map(|tag| Offer { tag: tag.clone(), name: name_in(&packs_of(tag, own), tag), own_file: changes(own, tag) })
        .collect()
}

/// Whether a file in `own` changes the words of `tag`: its own, in what it
/// says otherwise than the pack built in, or the person's English where it
/// stands in for a text the language lacks. A language only they have is
/// theirs whatever its file says.
pub(super) fn changes(own: &[OwnPack], tag: &Tag) -> bool {
    let Some(built_in) = shipped(tag) else { return true };
    let texts = Layer::new(tag, &built_in).0;
    name_in(&packs_of(tag, own), tag) != name_in(std::slice::from_ref(&built_in), tag)
        || Layer::of_own(tag, own).is_some_and(|own| rewords(&own, &texts))
        || Layer::of_own(&Tag::english(), own).is_some_and(|english| fills_in(&english, &texts))
}

/// Whether `own` has a text that says otherwise than `language`'s.
fn rewords(own: &Layer, language: &Layer) -> bool {
    let mut texts = own.texts.iter().zip(&language.texts);
    texts.any(|(own, text)| own.as_ref().is_some_and(|own| !own.says_as(text.as_ref())))
}

/// Whether `english` has a text that `language` lacks.
fn fills_in(english: &Layer, language: &Layer) -> bool {
    english.texts.iter().zip(&language.texts).any(|(english, text)| english.is_some() && text.is_none())
}

#[cfg(test)]
mod tests;
