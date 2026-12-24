use super::*;
use crate::language::messages::chat as says;
use crate::language::{read, Languages, OwnPack, Tag, Theirs};
use std::sync::Arc;

fn set_in(languages: &Languages, strong: bool) -> Vec<(String, Style)> {
    let device = |name: &str, key: &str| says::device(Theirs::name(name), Theirs::id(key));
    let said = says::removed(device("kai", "4f2c…a91e"), device("sam", "9c1d…2e7f"));
    let keys = vec!["4f2c…a91e".to_string(), "9c1d…2e7f".to_string()];
    let runs = set_apart(&languages.show(&said.into()), strong, &keys);
    runs.into_iter().map(|run| (run.words.text().to_string(), run.style)).collect()
}

fn as_said(runs: &[(&str, Style)]) -> Vec<(String, Style)> {
    runs.iter().map(|(words, style)| (words.to_string(), *style)).collect()
}

#[test]
fn every_fingerprint_is_in_mono_and_only_a_card_says_its_name_strong() {
    let line = |name| {
        as_said(&[
            ("kai ", name),
            ("4f2c…a91e", Style::Mono),
            (" left the chat, removed by sam ", Style::Plain),
            ("9c1d…2e7f", Style::Mono),
        ])
    };
    assert_eq!(set_in(&Languages::default(), false), line(Style::Plain));
    assert_eq!(set_in(&Languages::default(), true), line(Style::Strong));
}

#[test]
fn a_language_that_names_them_the_other_way_round_keeps_both_fingerprints_in_mono() {
    let tag = Tag::parse("ja").unwrap();
    let pack = Arc::new(read("[chat]\nremoved = \"{by}が{who}を外しました\"").unwrap());
    let japanese = Languages::choose(&tag, &[OwnPack { tag: tag.clone(), pack }]).unwrap();
    assert_eq!(
        set_in(&japanese, false),
        as_said(&[
            ("sam ", Style::Plain),
            ("9c1d…2e7f", Style::Mono),
            ("がkai ", Style::Plain),
            ("4f2c…a91e", Style::Mono),
            ("を外しました", Style::Plain),
        ])
    );
}
