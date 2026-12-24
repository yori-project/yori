use super::*;
use crate::language::{Languages, read};
use std::sync::Arc;

fn own(tag: &str, text: &str) -> OwnPack {
    OwnPack { tag: Tag::parse(tag).unwrap(), pack: Arc::new(read(text).unwrap()) }
}

fn labels(own: &[OwnPack]) -> Vec<String> {
    let english = Languages::default();
    offers(own).iter().map(|offer| english.show(&offer.label().into()).text().to_string()).collect()
}

#[test]
fn the_languages_built_in_are_offered_english_first() {
    assert_eq!(labels(&[]), ["English (en)", "日本語 (ja)"]);
    assert_eq!(Languages::default().offers(), offers(&[]));
}

/// A file that calls itself by another language's name still shows its tag.
#[test]
fn a_language_of_the_persons_shows_its_tag_and_that_it_is_theirs() {
    let packs = [own("fr", "name = \"日本語\""), own("de", "")];
    assert_eq!(labels(&packs), ["English (en)", "日本語 (ja)", "日本語 (fr) · your file", "de (de) · your file"]);
}

#[test]
fn a_file_that_edits_a_language_marks_it() {
    assert_eq!(labels(&[own("ja", "words.cancel = \"やめる\"")]), ["English (en)", "日本語 (ja) · your file"]);
}

/// The Japanese built in has every text, so nothing in it comes from the
/// person's English.
#[test]
fn the_persons_english_marks_only_the_languages_it_shows_in() {
    let english = [own("en", "words.cancel = \"Stop\"")];
    assert_eq!(labels(&english), ["English (en) · your file", "日本語 (ja)"]);
}
