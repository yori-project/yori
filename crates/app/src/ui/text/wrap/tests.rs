use super::*;
use crate::language::Theirs;

/// `text` in lines at most `width` letters long, a full-width one counted twice.
fn lines(text: &str, width: usize) -> Vec<&str> {
    let wide = |text: &str| text.chars().map(|c| if c >= '\u{3000}' { 2 } else { 1 }).sum::<usize>();
    let rows = rows(text, |row| wide(text[row].trim_end()) <= width);
    assert_eq!(rows.iter().map(|row| &text[row.clone()]).collect::<String>(), text, "nothing is left out");
    rows.into_iter().map(|row| &text[trimmed(text, row)]).collect()
}

#[test]
fn a_line_breaks_between_words() {
    assert_eq!(lines("one two three", 100), ["one two three"]);
    assert_eq!(lines("one two three", 7), ["one two", "three"]);
    assert_eq!(lines("one  two", 4), ["one", "two"]);
}

#[test]
fn a_word_wider_than_a_line_goes_over_as_many_as_it_needs() {
    assert_eq!(lines("a wonderful day", 5), ["a", "wonde", "rful", "day"]);
    assert_eq!(lines("e\u{301}e\u{301}e\u{301}", 2), ["e\u{301}", "e\u{301}", "e\u{301}"], "a letter keeps its accent");
    let long = "x".repeat(700);
    assert_eq!(lines(&long, 300).iter().map(|line| line.len()).collect::<Vec<_>>(), [300, 300, 100]);
    let after = format!("{long} a");
    assert_eq!(lines(&after, 702), [&after], "a long one that fits has the next beside it");
    assert_eq!(lines("文字", 1), ["文", "字"], "one letter at least");
}

#[test]
fn no_japanese_line_starts_with_a_closing_mark_or_ends_with_an_opening_one() {
    let text = "「設定」を開くと、ファイルが（もう一度）読まれます。ちょっと待って！終わったら、「完了」と出ます。";
    for width in 6..60 {
        for line in lines(text, width) {
            assert!(!line.starts_with(['、', '。', '」', '）', '！', 'ょ', 'っ', 'ァ', 'ー']), "{width}: {line}");
            assert!(!line.ends_with(['「', '（']), "{width}: {line}");
        }
    }
    assert_eq!(lines("設定を開く", 6), ["設定を", "開く"]);
}

#[test]
fn a_name_in_latin_letters_stays_whole_in_japanese() {
    assert_eq!(lines("これはYoriです", 8), ["これは", "Yoriです"]);
}

#[test]
fn a_path_breaks_after_a_slash_and_an_option_stays_whole() {
    assert_eq!(lines("feature/languages", 10), ["feature/", "languages"]);
    assert_eq!(lines("run it --json", 9), ["run it", "--json"]);
    assert_eq!(lines("in /home/api", 6), ["in", "/home/", "api"]);
}

#[test]
fn an_ending_that_opens_a_word_stays_on_its_line() {
    for text in ["foo -", "cd ~/", "run --", "src/(x)/"] {
        assert_eq!(lines(text, 100), [text]);
    }
}

#[test]
fn a_mark_after_a_space_stays_with_its_word() {
    assert_eq!(lines("on Supprimer ?", 12), ["on", "Supprimer ?"]);
}

#[test]
fn a_name_shortened_in_its_middle_stays_whole() {
    assert_eq!(lines("key 8eac…4a4f", 9), ["key", "8eac…4a4f"]);
    assert_eq!(lines("待って…終わり", 8), ["待って…", "終わり"], "words may break after one");
}

#[test]
fn a_line_feed_ends_a_line_and_an_empty_line_is_kept() {
    assert_eq!(lines("one\n\ntwo\n", 10), ["one", "", "two", ""]);
    assert_eq!(lines("", 10), [""]);
}

#[test]
fn a_long_word_is_never_measured_whole() {
    let paste = "x".repeat(100_000);
    let mut longest = 0;
    rows(&paste, |row| {
        longest = longest.max(row.len());
        row.len() <= 50
    });
    assert!(longest <= LONG, "{longest}");
}

#[test]
fn wrapped_words_keep_where_they_came_from() {
    let words = Shown::from(Theirs::name("one two three"));
    let lines = Fonts::bundled().wrap(Face::Ui, 13.0, &words, 50.0);
    assert!(lines.len() > 1 && lines.iter().all(|line| line.origin() == words.origin() && !line.is_cut()), "{lines:?}");
    assert!(Fonts::bundled().wrap(Face::Ui, 13.0, &Shown::default(), 50.0).is_empty());
}
