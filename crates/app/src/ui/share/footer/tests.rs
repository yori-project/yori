use super::*;
use crate::language::{Languages, OwnPack, Said, Tag, read};
use std::sync::Arc;

fn pieces_in(languages: &Languages) -> Vec<(String, bool, bool)> {
    let sentence = languages.show(&Said::from(sharing::footer(sharing::footer_link())));
    let pieces = pieces(&sentence, &mut Fonts::bundled(), 12.0);
    pieces.into_iter().map(|piece| (piece.words.text().to_string(), piece.link, piece.joined)).collect()
}

#[test]
fn the_link_is_the_sessions_history_and_keeps_the_full_stop_beside_it() {
    let pieces = pieces_in(&Languages::default());
    let link: Vec<&str> = pieces.iter().filter(|(_, link, _)| *link).map(|(words, ..)| words.as_str()).collect();
    assert_eq!(link, ["session's", "history"]);
    assert_eq!(pieces.last(), Some(&(".".to_string(), false, true)));
}

#[test]
fn a_language_may_start_the_sentence_with_the_link() {
    let tag = Tag::parse("ja").unwrap();
    let text = "[sharing]\nfooter = \"{link}に記録 されます\"\nfooter_link = \"履歴\"";
    let pack = Arc::new(read(text).unwrap());
    let japanese = Languages::choose(&tag, &[OwnPack { tag: tag.clone(), pack }]).unwrap();
    let piece = |words: &str, link, joined| (words.to_string(), link, joined);
    assert_eq!(
        pieces_in(&japanese),
        [piece("履歴", true, false), piece("に記録", false, true), piece("されます", false, false)]
    );
}
