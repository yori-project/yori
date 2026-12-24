use super::*;
use crate::language::languages::faults_in_own;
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

#[test]
fn a_file_that_changes_nothing_marks_nothing() {
    let same = include_str!("../../../languages/ja.toml");
    for text in ["", "nothing.of_ours = \"x\"", "name = \"日本語\"", same] {
        assert_eq!(labels(&[own("ja", text)]), ["English (en)", "日本語 (ja)"], "{:.40}", text);
    }
}

/// Neither the language's own file nor the person's English takes the mark
/// away, in whichever language it is read.
#[test]
fn no_file_changes_how_languages_are_listed() {
    let unmarked = "settings.language_own = \"{name} ({tag})\"\nsettings.language_named = \"{tag}: {name}\"";
    let packs = [own("en", unmarked), own("fr", unmarked)];
    for tag in ["en", "fr"] {
        let shown = Languages::choose(&Tag::parse(tag).unwrap(), &packs).unwrap();
        let listed: Vec<_> = shown.offers().iter().map(|o| shown.show(&o.label().into()).text().to_string()).collect();
        assert_eq!(listed, ["English (en)", "日本語 (ja)", "fr (fr) · your file"], "in {tag}");
    }
    let told =
        faults_in_own(&packs[1].tag, &packs[1].pack).iter().map(|fault| fault.said().in_english()).collect::<Vec<_>>();
    let why = "can't be changed: it marks the languages your files change";
    assert_eq!(told, [format!("`settings.language_own` {why}"), format!("`settings.language_named` {why}")]);
}

#[test]
fn the_persons_english_fills_in_a_language_that_lacks_the_text() {
    let layer = |text: &str| Layer::new(&Tag::english(), &read(text).unwrap()).0;
    let (cancel, done) = (layer("words.cancel = \"Stop\""), layer("words.done = \"Fini\""));
    assert!(fills_in(&cancel, &done));
    assert!(!fills_in(&cancel, &layer("words.cancel = \"Annuler\"")));
}

/// The Japanese built in has every text, so nothing in it comes from the
/// person's English.
#[test]
fn the_persons_english_marks_only_the_languages_it_shows_in() {
    let english = [own("en", "words.cancel = \"Stop\"")];
    assert_eq!(labels(&english), ["English (en) · your file", "日本語 (ja)"]);
}
