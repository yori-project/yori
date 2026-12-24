use super::*;
use crate::language::{OwnPack, faults_in_own, read};
use std::sync::Arc;

/// Languages that count in every way there is: two forms, one form, `one`
/// for several numbers, and all six.
const TAGS: [&str; 7] = ["en", "ja", "fr", "ru", "ko", "ar", "pt-BR"];

fn tag(name: &str) -> Tag {
    Tag::parse(name).unwrap()
}

/// `file` with every text's line in use.
fn in_use(file: &str) -> String {
    let (notes, texts) = file.split_once("# name = ").unwrap();
    let mut out = notes.to_string();
    for line in format!("# name = {texts}").lines() {
        let used = line.strip_prefix("# ").filter(|line| !line.starts_with("English: "));
        out.push_str(used.unwrap_or(line));
        out.push('\n');
    }
    out
}

#[test]
fn the_file_made_changes_nothing() {
    for tag in TAGS.map(tag) {
        let pack = read(&file_to_edit(&tag)).unwrap();
        assert_eq!((&pack.name, pack.font_region, pack.texts.len()), (&None, None, 0), "{tag}");
        assert_eq!(faults_in_own(&tag, &pack), [], "{tag}");
    }
}

#[test]
fn every_text_put_in_use_is_one_yori_can_use() {
    for tag in TAGS.map(tag) {
        let pack = read(&in_use(&file_to_edit(&tag))).unwrap();
        assert_eq!(faults_in_own(&tag, &pack), [], "{tag}");
        let left_out = TEXTS.iter().filter(|spec| !pack.texts.contains_key(spec.name)).count();
        assert_eq!(left_out, TEXTS.iter().filter(|spec| yoris_own(spec.name)).count(), "{tag}");
    }
}

#[test]
fn a_built_in_language_put_in_use_says_what_it_said() {
    for tag in ["en", "ja"].map(tag) {
        let pack = Arc::new(read(&in_use(&file_to_edit(&tag))).unwrap());
        let own = [OwnPack { tag: tag.clone(), pack }];
        assert!(!crate::language::Languages::choose(&tag, &own).unwrap().own_file(), "{tag}: no word is changed");
    }
}

#[test]
fn each_text_has_its_english_beside_it_but_in_english() {
    let japanese = file_to_edit(&tag("ja"));
    assert!(japanese.starts_with("# Yori in 日本語 (ja). "), "{}", &japanese[..80]);
    let cancel = "# English: \"Cancel\"\n# cancel = \"キャンセル\"\n";
    assert!(japanese.contains(cancel));
    assert!(!file_to_edit(&tag("en")).contains("# English:"));
}

#[test]
fn a_new_language_starts_with_the_forms_it_can_use() {
    let line = |name: &str| {
        let file = file_to_edit(&tag(name));
        file.lines().find(|line| line.starts_with("# remove_question_open = ")).unwrap().to_string()
    };
    // Its `one` says no number: right in German, where it is only ever 1,
    // but in French it is 0 too, and Korean has none.
    assert!(line("de").contains("{ one = "));
    assert!(!line("fr").contains("one = "));
    assert!(line("ko").starts_with("# remove_question_open = \"Remove {machine}?"));
}
