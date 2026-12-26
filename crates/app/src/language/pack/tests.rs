use super::*;

fn faults(text: &str) -> Vec<(usize, String)> {
    let line = |at: usize| text[..at].matches('\n').count() + 1;
    read(text).unwrap().faults.into_iter().map(|fault| (line(fault.at), fault.said().in_english())).collect()
}

#[test]
fn a_bad_text_is_reported_where_it_is_and_the_rest_is_read() {
    let text = "[share]\ntitle = \"Share\"\n\n[chat]\ntitle = 3\nopen = \"Open\"\n";
    assert_eq!(faults(text), [(5, "`chat.title` should be text in quotes".to_string())]);
    let pack = read(text).unwrap();
    assert_eq!(pack.texts.keys().collect::<Vec<_>>(), ["chat.open", "share.title"]);
}

#[test]
fn each_fault_says_what_is_wrong() {
    for (text, what) in [
        ("title = \"x\"", "`title` should be in an area, such as [footer]"),
        ("name = 1", "`name` should be text in quotes"),
        ("name = \" \"", "`name` should be 1 to 64 characters"),
        ("font_region = \"XX\"", "`font_region` should be \"JP\", \"KR\", \"SC\", \"TC\", \"HK\" or \"none\""),
        ("a.b = \"\"", "`a.b` is empty"),
        ("a.b = \"\\u200D \\u200C\"", "`a.b` is empty"),
        ("a.b = \"{x\"", "`a.b` has a brace on its own: write `{{` or `}}` for one"),
        ("a.b = \"x}\"", "`a.b` has a brace on its own: write `{{` or `}}` for one"),
        ("a.b = \"{X y}\"", "`a.b` has `{X y}`: a value's name is lower-case letters, digits and underscores"),
        ("a.b = { one = \"x\" }", "`a.b` needs a form for `other`"),
        ("a.b = { one = 1, other = \"x\" }", "`a.b.one` should be text in quotes"),
        ("a.b = { lots = \"x\" }", "`a.b` has a form `lots`: forms are zero, one, two, few, many and other"),
        ("a.b = \"x\\ny\"", "`a.b` holds a character that can't be seen (U+000A)"),
        ("a.b = \"x\\u202Ey\"", "`a.b` holds a character that can't be seen (U+202E)"),
        ("a.b = \"x\\u200By\"", "`a.b` holds a character that can't be seen (U+200B)"),
    ] {
        assert_eq!(faults(text), [(1, what.to_string())], "{text}");
    }
    assert_eq!(faults(&format!("a.b = \"{}\"", "x".repeat(2_001)))[0].1, "`a.b` is over 2000 characters");
}

#[test]
fn doubled_braces_are_braces_and_values_keep_their_kind() {
    let pack = read("a.b = \"{{{who}}} {why:message}\"").unwrap();
    let value = |name: &str, message| Piece::Value { name: name.into(), message };
    let words = |words: &str| Piece::Words(words.into());
    assert_eq!(
        pack.texts["a.b"].forms[&Form::Other],
        [words("{"), value("who", false), words("} "), value("why", true)]
    );
}

#[test]
fn a_file_that_isnt_toml_isnt_read() {
    assert!(read("[footer").is_err());
}
