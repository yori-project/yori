use super::super::said::Theirs;
use super::super::{messages, read};
use super::*;

fn tag(text: &str) -> Tag {
    Tag::parse(text).unwrap()
}

fn own(name: &str, text: &str) -> OwnPack {
    OwnPack { tag: tag(name), pack: Arc::new(read(text).unwrap()) }
}

fn words(languages: &Languages, message: Message) -> String {
    languages.show(&message.into()).text().to_string()
}

fn why(name: &str, text: &str) -> Vec<String> {
    faults(&tag(name), &read(text).unwrap()).into_iter().map(|fault| fault.said().in_english()).collect()
}

#[test]
fn the_packs_built_in_are_toml_and_english_has_no_faults_and_is_listed_in_order() {
    for (name, text) in SHIPPED {
        assert!(read(text).is_ok(), "{name}");
    }
    assert_eq!(why("en", SHIPPED[0].1), Vec::<String>::new());
    assert!(TEXTS.is_sorted_by(|a, b| a.name < b.name), "texts are looked up by a search");
}

#[test]
fn english_counts_as_english_does() {
    let english = Languages::default();
    assert_eq!(words(&english, messages::footer::problems(1)), "1 problem in your settings files");
    assert_eq!(words(&english, messages::footer::problems(21)), "21 problems in your settings files");
}

#[test]
fn each_language_takes_the_form_its_own_rules_give() {
    let text = r#"footer.problems = { one = "{count} A", few = "{count} B", many = "{count} C", other = "{count} D" }"#;
    let russian = Languages::choose(&tag("ru"), &[own("ru", text)]).unwrap();
    let said: Vec<String> = [1, 2, 5, 21].map(|n| words(&russian, messages::footer::problems(n))).into();
    assert_eq!(said, ["1 A", "2 B", "5 C", "21 A"]);
}

#[test]
fn a_form_left_out_uses_other() {
    let french = own("fr", r#"footer.problems = { other = "{count} problèmes" }"#);
    let french = Languages::choose(&tag("fr"), &[french]).unwrap();
    assert_eq!(words(&french, messages::footer::problems(1)), "1 problèmes");
}

#[test]
fn a_text_comes_from_the_persons_pack_then_their_english_then_ours() {
    let packs = [
        own("ko", "[footer]\nconnecting = \"연결 중\""),
        own("en", "[footer]\nconnecting = \"hang on\"\nunavailable = \"no daemon\""),
    ];
    let korean = Languages::choose(&tag("ko"), &packs).unwrap();
    assert_eq!(words(&korean, messages::footer::connecting()), "연결 중");
    assert_eq!(words(&korean, messages::footer::unavailable()), "no daemon");
    assert_eq!(words(&korean, messages::commands::connect_machine()), "Add a machine");
    let english = Languages::choose(&Tag::english(), &packs).unwrap();
    assert_eq!(words(&english, messages::footer::connecting()), "hang on");
    assert_eq!(Languages::english(&messages::footer::connecting().into()), "connecting to the daemon…");
}

#[test]
fn another_language_from_the_same_packs_keeps_the_persons_texts() {
    let packs = [own("ja", "name = \"日本語\""), own("en", "[words]\ncancel = \"Stop\"")];
    let japanese = Languages::choose(&tag("ja"), &packs).unwrap();
    let english = japanese.instead(&tag("en"));
    assert_eq!((english.chosen(), english.own_file()), (&tag("en"), true));
    assert_eq!(words(&english, crate::language::messages::words::cancel()), "Stop");
    assert_eq!(japanese.instead(&tag("fr")).chosen(), &tag("en"), "none has it");
}

/// A line of the person's own changes that text alone.
#[test]
fn a_language_built_in_has_its_own_words_but_for_those_the_person_changes() {
    let packs = [own("ja", r#"footer.settings = "せってい {keys}""#)];
    let japanese = Languages::choose(&tag("ja"), &packs).unwrap();
    assert_eq!(words(&japanese, messages::footer::settings(Theirs::keys("⌘,"))), "せってい ⌘,");
    assert_eq!(words(&japanese, messages::footer::problems(1)), "設定ファイルに1件の問題があります");
    assert_eq!(japanese.name(), "日本語");
}

#[test]
fn a_language_no_pack_has_isnt_chosen() {
    assert!(Languages::choose(&tag("ja-JP"), &[]).is_none());
}

#[test]
fn a_value_that_looks_like_a_text_is_put_in_as_it_is() {
    let shown = Languages::default().show(&messages::footer::settings(Theirs::keys("{keys} {{x}}")).into());
    assert_eq!(shown.text(), "Settings {keys} {{x}}");
    assert_eq!(shown.origin(), &Origin::Message { name: "footer.settings", values: vec![(9..21, Origin::Theirs)] });
}

#[test]
fn a_text_that_cant_stand_for_the_english_is_reported_and_english_shows() {
    let left_out = r#"footer.settings = "설정""#;
    assert_eq!(why("ko", left_out), ["`footer.settings` leaves out `{keys}`"]);
    let korean = Languages::choose(&tag("ko"), &[own("ko", left_out)]).unwrap();
    assert_eq!(words(&korean, messages::footer::settings(Theirs::keys("⌘,"))), "Settings ⌘,");
    assert_eq!(
        why("ja", r#"footer.connecting = "{who}""#),
        ["`footer.connecting` has `{who}`, which the English doesn't"]
    );
    assert_eq!(why("ja", r#"footer.nothing = "x""#), ["`footer.nothing` isn't a text of Yori's"]);
}

#[test]
fn a_count_is_left_out_only_where_the_form_is_one_number() {
    let one = r#"footer.problems = { one = "a problem", other = "{count} problems" }"#;
    assert_eq!(why("en", one), Vec::<String>::new());
    assert_eq!(why("ru", one), ["`footer.problems` leaves out `{count}`"], "Russian's `one` is 21 too");
    assert_eq!(why("ja", r#"footer.problems = "問題""#), ["`footer.problems` leaves out `{count}`"]);
}

#[test]
fn the_test_language_marks_every_text_and_makes_it_longer() {
    let test = Languages::choose(&tag("qps-Ploc"), &[]).unwrap();
    assert_eq!(words(&test, messages::commands::connect_machine()), "⟦Ådd à màchïné······⟧");
    assert_eq!(words(&test, messages::footer::settings(Theirs::keys("⌘,"))), "⟦Séttïngs ⌘,····⟧");
}

/// French has a form for every whole number of millions, which one million
/// alone would hide.
#[test]
fn a_form_that_repeats_only_on_millions_keeps_its_count() {
    let text = r#"footer.problems = { one = "{count} A", many = "un million", other = "{count} B" }"#;
    assert_eq!(why("fr", text), ["`footer.problems` leaves out `{count}`"]);
}

#[test]
fn a_pack_kept_holds_only_texts_yori_has() {
    let pack = known(read("[footer]\nconnecting = \"x\"\nnothing = \"x\"\nbroken = 1\n").unwrap());
    assert_eq!(pack.texts.keys().collect::<Vec<_>>(), ["footer.connecting"]);
    assert!(pack.faults.is_empty());
}

/// Whoever mends a file reads why in the language they are in.
#[test]
fn what_is_wrong_in_a_file_is_said_in_the_language_chosen() {
    let japanese = own("ja", r#"config.empty = "`{key}`が空です""#);
    let japanese = Languages::choose(&tag("ja"), &[japanese]).unwrap();
    let file = read(r#"footer.connecting = """#).unwrap();
    let said: Vec<String> =
        faults(&tag("ja"), &file).iter().map(|fault| japanese.show(&fault.said()).text().to_string()).collect();
    assert_eq!(said, ["`footer.connecting`が空です"]);
}
