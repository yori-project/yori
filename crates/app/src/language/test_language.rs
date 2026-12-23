//! A language made from English for tests: every text bracketed, accented and
//! longer, so words no pack holds, and words cut off, stand out.

use super::pack::{Pack, Piece};

/// Its tag: Unicode's for a made-up language.
pub(super) const TAG: &str = "qps-Ploc";

/// `english` as the test language says it.
pub(super) fn pack(english: &Pack) -> Pack {
    let mut pack = english.clone();
    pack.name = Some("⟦Test⟧".into());
    for pieces in pack.texts.values_mut().flat_map(|text| text.forms.values_mut()) {
        let mut length = 0;
        for piece in pieces.iter_mut() {
            if let Piece::Words(words) = piece {
                length += words.chars().count();
                *words = words.chars().map(accented).collect();
            }
        }
        pieces.insert(0, Piece::Words("⟦".into()));
        pieces.push(Piece::Words(format!("{}⟧", "·".repeat((length * 2).div_ceil(5)))));
    }
    pack
}

fn accented(c: char) -> char {
    match c {
        'a' => 'à',
        'e' => 'é',
        'i' => 'ï',
        'o' => 'ô',
        'u' => 'ü',
        'A' => 'Å',
        'E' => 'É',
        'O' => 'Ø',
        other => other,
    }
}
