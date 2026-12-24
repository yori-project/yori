use super::*;

fn person(name: &str) -> Onlooker {
    Onlooker { name: name.into(), who: Who::Person, id: None }
}

fn device(name: &str) -> Onlooker {
    Onlooker { name: name.into(), who: Who::YourDevice, id: None }
}

fn here() -> Onlooker {
    Onlooker { name: "desktop".into(), who: Who::WindowHere, id: None }
}

fn run() -> Said {
    Theirs::code("cargo run").into()
}

fn api() -> Said {
    Theirs::name("api").into()
}

fn text(named: &[Onlooker]) -> String {
    pane_question(named, &[]).text.in_english()
}

#[test]
fn one_two_and_three_or_more_people_are_named_in_the_listings_order() {
    assert_eq!(text(&[person("kai")]), "kai is watching: end it for everyone?");
    assert_eq!(text(&[person("kai"), person("sam")]), "kai and sam are watching: end it for everyone?");
    assert_eq!(
        text(&[person("kai"), person("sam"), person("lee")]),
        "kai and 2 others are watching: end it for everyone?"
    );
    assert_eq!(
        text(&[person("kai"), person("sam"), person("lee"), person("ada")]),
        "kai and 3 others are watching: end it for everyone?"
    );
    assert_eq!(pane_question(&[person("kai")], &[]).confirm.in_english(), "End for everyone");
}

#[test]
fn your_own_connections_are_ended_there_too() {
    let words = pane_question(&[device("laptop")], &[]);
    assert_eq!(words.text.in_english(), "your laptop is watching: end it there too?");
    assert_eq!(words.confirm.in_english(), "End there too");
    assert_eq!(
        text(&[device("laptop"), device("desktop")]),
        "your laptop and your desktop are watching: end it there too?"
    );
    assert_eq!(text(&[here()]), "another window here is watching: end it there too?");
    // With another person among them, it ends for everyone.
    let words = pane_question(&[person("kai"), device("laptop")], &[]);
    assert_eq!(words.text.in_english(), "kai and your laptop are watching: end it for everyone?");
    assert_eq!(words.confirm.in_english(), "End for everyone");
}

#[test]
fn with_nobody_else_left_it_asks_plainly() {
    let words = pane_question(&[], &[]);
    assert_eq!(words.text.in_english(), "Nobody else is watching now: end it?");
    assert_eq!(words.confirm.in_english(), "End");
    let words = tab_question(&[], &[], 2);
    assert_eq!(words.text.in_english(), "Nobody else is watching this tab's terminals now: end them?");
    assert_eq!(words.confirm.in_english(), "End");
}

#[test]
fn a_tab_counts_its_watched_terminals() {
    let words = tab_question(&[person("kai")], &[], 2);
    assert_eq!(words.text.in_english(), "kai is watching 2 of this tab's terminals: end them for everyone?");
    assert_eq!(words.confirm.in_english(), "End for everyone");
    assert_eq!(
        tab_question(&[person("kai")], &[], 1).text.in_english(),
        "kai is watching 1 of this tab's terminals: end them for everyone?"
    );
    assert_eq!(
        tab_question(&[person("kai"), person("sam")], &[], 3).text.in_english(),
        "kai and sam are watching 3 of this tab's terminals: end them for everyone?"
    );
}

#[test]
fn end_terminal_names_who_is_watching_and_keeps_its_words_with_nobody() {
    let asked = |named: &[Onlooker]| end_terminal_question(run(), api(), named, &[]);
    assert_eq!(asked(&[]).text.in_english(), "End `cargo run` in api? Its program is stopped.");
    assert_eq!(
        asked(&[person("kai")]).text.in_english(),
        "End `cargo run` in api? kai is watching: it ends for everyone."
    );
    assert_eq!(
        asked(&[person("kai"), person("sam")]).text.in_english(),
        "End `cargo run` in api? kai and sam are watching: it ends for everyone."
    );
    assert_eq!(
        asked(&[person("kai"), person("sam"), person("lee")]).text.in_english(),
        "End `cargo run` in api? kai and 2 others are watching: it ends for everyone."
    );
    assert_eq!(asked(&[person("kai")]).confirm.in_english(), "End");
}

#[test]
fn newcomers_once_marked_are_named_first() {
    let (kai, sam, lee) = (person("kai"), person("sam"), person("lee"));
    assert_eq!(
        pane_question(&[kai.clone(), sam.clone()], std::slice::from_ref(&sam)).text.in_english(),
        "sam (new) and kai are watching: end it for everyone?"
    );
    assert_eq!(
        pane_question(&[kai.clone(), sam.clone(), lee.clone()], std::slice::from_ref(&lee)).text.in_english(),
        "lee (new) and 2 others are watching: end it for everyone?"
    );
    assert_eq!(
        pane_question(&[kai.clone(), sam.clone(), lee.clone()], &[sam.clone(), lee.clone()]).text.in_english(),
        "sam (new), lee (new) and 1 other are watching: end it for everyone?"
    );
    // Someone marked who has gone since isn't named.
    assert_eq!(
        pane_question(std::slice::from_ref(&kai), std::slice::from_ref(&sam)).text.in_english(),
        "kai is watching: end it for everyone?"
    );
}

#[test]
fn a_watchers_footer_says_who_ended_it_when_its_machine_says() {
    let person = |name: &str, is_you| yori_client::Person {
        name: name.into(),
        fingerprint: None,
        is_you,
        is_this_device: false,
    };
    assert_eq!(ended_line(Some(&person("kai", false)), run(), api()).in_english(), "kai ended `cargo run` in api");
    assert_eq!(
        ended_line(Some(&person("desktop", true)), run(), api()).in_english(),
        "your desktop ended `cargo run` in api"
    );
    assert_eq!(ended_line(None, run(), api()).in_english(), "`cargo run` in api ended");
}
