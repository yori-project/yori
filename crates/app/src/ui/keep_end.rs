//! A line fitted in a width with its end kept: the action it offers, or the
//! pane or terminal it names.

use super::text::{Face, Fonts};
use crate::language::Shown;

/// `full` in `room`: whole if it fits; else `short` (the same said shorter)
/// whole if it fits; else, of two things joined, the first cut and the last
/// whole.
pub(super) fn fit_keeping_end(
    fonts: &mut Fonts,
    (face, size): (Face, f32),
    full: Shown,
    short: Option<Shown>,
    room: f32,
) -> Shown {
    if fonts.measure(face, size, full.text()) <= room {
        return full;
    }
    let words = short.unwrap_or(full);
    if fonts.measure(face, size, words.text()) <= room {
        return words;
    }
    let Some(gap) = words.gap() else { return fonts.fit_shown(face, size, words, room) };
    let (first, end, last) = (&words.text()[..gap.start], &words.text()[gap.start..], &words.text()[gap.end..]);
    let end_w = fonts.measure(face, size, end);
    let fitted = if end_w >= room {
        fonts.fit(face, size, last, room)
    } else {
        fonts.fit(face, size, first, room - end_w) + end
    };
    words.cut_to(fitted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::messages::words;
    use crate::language::{Languages, Theirs};

    #[test]
    fn the_end_stays_whole_however_little_room_the_words_have() {
        let (mut fonts, languages) = (Fonts::bundled(), Languages::default());
        let line = |first: &str| languages.show(&words::joined(Theirs::name(first), Theirs::name("take")).into());
        let (full, short) = (line("kai drives: your keys go nowhere"), line("kai drives"));
        let look = (Face::Ui, 13.0);
        let width = |fonts: &mut Fonts, shown: &Shown| fonts.measure(look.0, look.1, shown.text());
        let (all, less) = (width(&mut fonts, &full), width(&mut fonts, &short));
        let mut fitted = |room: f32| fit_keeping_end(&mut fonts, look, full.clone(), Some(short.clone()), room);
        assert_eq!(fitted(all + 1.0), full, "room for all of it");
        assert_eq!(fitted(all - 1.0), short, "said shorter before anything is cut");
        let cut = fitted(less - 1.0);
        assert!(cut.is_cut() && cut.text().starts_with("kai") && cut.text().ends_with(" · take"), "{cut:?}");
        assert_eq!(fitted(less / 2.0).text().rsplit(' ').next(), Some("take"));
    }
}
