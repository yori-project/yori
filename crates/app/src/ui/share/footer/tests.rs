use super::*;
use crate::language::{Languages, OwnPack, Said, Tag, read};
use std::sync::Arc;

/// Each line's parts in lines `width` wide: their words, and whether they are the link's.
fn lines_in(languages: &Languages, width: f32) -> Vec<Vec<(String, bool)>> {
    let sentence = languages.show(&Said::from(sharing::footer(sharing::footer_link())));
    let lines = lines_of(&sentence, &mut Fonts::bundled(), 12.0, width);
    let parts = |line: Vec<Piece>| line.into_iter().map(|piece| (piece.words.text().to_string(), piece.link)).collect();
    lines.into_iter().map(parts).collect()
}

#[test]
fn the_link_is_the_sessions_history_and_keeps_the_full_stop_beside_it() {
    for width in [60.0, 120.0, 250.0, 2000.0] {
        let lines = lines_in(&Languages::default(), width);
        let link: Vec<&str> =
            lines.iter().flatten().filter(|(_, link)| *link).map(|(words, _)| words.as_str()).collect();
        assert_eq!(link.join(" ").replace("  ", " "), "session's history", "{width}");
        let last = lines.last().unwrap();
        assert!(last[last.len() - 2].1 && last[last.len() - 1] == (".".to_string(), false), "{width}: {last:?}");
    }
}

#[test]
fn a_language_may_start_the_sentence_with_the_link() {
    let tag = Tag::parse("ja").unwrap();
    let text = "[sharing]\nfooter = \"{link}に記録されます\"\nfooter_link = \"履歴\"";
    let pack = Arc::new(read(text).unwrap());
    let japanese = Languages::choose(&tag, &[OwnPack { tag: tag.clone(), pack }]).unwrap();
    let part = |words: &str, link| (words.to_string(), link);
    assert_eq!(lines_in(&japanese, 2000.0), [vec![part("履歴", true), part("に記録されます", false)]]);
}
