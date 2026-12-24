//! The languages there are to choose, as Settings and the quick start list
//! them. Each shows its tag beside its name, and whether a file of the
//! person's changes its words: such a file holds the words of trust
//! questions too, so it can't pass for a language Yori wrote.

use super::languages::{Layer, name_in, own_pack, packs_of, shipped, shipped_tags};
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

/// Whether a file in `own` changes the words of `tag`: its own, or the
/// person's English where it stands in for a text the language lacks.
pub(super) fn changes(own: &[OwnPack], tag: &Tag) -> bool {
    if own_pack(tag, own).is_some() {
        return true;
    }
    let (Some(english), Some(pack)) = (own_pack(&Tag::english(), own), shipped(tag)) else { return false };
    let (english, language) = (Layer::new(&Tag::english(), &english).0, Layer::new(tag, &pack).0);
    english.texts.iter().zip(&language.texts).any(|(english, own)| english.is_some() && own.is_none())
}

#[cfg(test)]
mod tests;
