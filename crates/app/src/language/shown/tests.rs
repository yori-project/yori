use super::*;

/// "Remove api from lab?", in which both names are someone's.
fn remove() -> Shown {
    let values = vec![(7..10, Origin::Theirs), (16..19, Origin::Theirs)];
    Shown::new("Remove api from lab?".into(), Origin::Message { name: "test.remove", values })
}

fn values(shown: &Shown) -> Vec<&str> {
    let Origin::Message { values, .. } = shown.origin() else { panic!("a message") };
    values.iter().map(|(at, _)| &shown.text()[at.clone()]).collect()
}

#[test]
fn a_cut_text_keeps_what_is_left_of_its_values() {
    assert_eq!(values(&remove().cut_to("Remove api…".into())), ["api"]);
    assert_eq!(values(&remove().cut_to("Remove a…".into())), ["a"]);
    assert_eq!(values(&remove().cut_to("Rem… from lab?".into())), ["lab"], "cut before its end");
    assert!(remove().cut_to("Rem…".into()).is_cut());
}

#[test]
fn a_message_in_a_message_is_cut_with_it() {
    let origin = Origin::Message { name: "test.why", values: vec![(4..24, remove().origin().clone())] };
    let shown = Shown::new("no: Remove api from lab?".into(), origin).cut_to("no: Remove ap…".into());
    let Origin::Message { values, .. } = shown.origin() else { panic!("a message") };
    let (at, Origin::Message { values, .. }) = &values[0] else { panic!("a message in it") };
    assert_eq!((&shown.text()[at.clone()], values[0].0.clone()), ("Remove ap", 7..9));
}

#[test]
fn a_wrapped_text_keeps_the_values_of_each_line() {
    let lines = remove().split(vec!["Remove api".into(), "from lab?".into()]);
    assert_eq!(lines.iter().map(values).collect::<Vec<_>>(), [["api"], ["lab"]]);
    assert!(lines.iter().all(|line| !line.is_cut()));
}

#[test]
fn a_text_in_capitals_keeps_its_values_where_they_moved_to() {
    let origin = Origin::Message { name: "test.on", values: vec![(7..13, Origin::Theirs), (17..20, Origin::Theirs)] };
    let shown = Shown::new("ß tab straß on lab".into(), origin).to_uppercase();
    assert_eq!((shown.text(), values(&shown)), ("SS TAB STRASS ON LAB", vec!["STRASS", "LAB"]));
}

#[test]
fn a_cut_line_of_two_things_says_where_they_meet() {
    let origin =
        Origin::Message { name: "words.joined", values: vec![(0..10, Origin::Theirs), (14..18, Origin::Theirs)] };
    let shown = Shown::new("kai drives · take".into(), origin);
    let gap = shown.gap().expect("two things");
    assert_eq!((&shown.text()[..gap.start], &shown.text()[gap.end..]), ("kai drives", "take"));
    assert_eq!(remove().gap(), None, "another message's values aren't two things joined");
}

#[test]
fn a_capital_first_letter_moves_no_value() {
    let origin = Origin::Message { name: "test.take", values: vec![(5..8, Origin::Theirs)] };
    let shown = Shown::new("take api".into(), origin).capitalised();
    assert_eq!((shown.text(), values(&shown)), ("Take api", vec!["api"]));
    // A letter whose capital is longer would move them: left as it is.
    assert_eq!(Shown::new("ŉ".into(), Origin::AsSent).capitalised().text(), "ŉ");
}

#[test]
fn a_name_keeps_its_own_first_letter_wherever_a_sentence_starts_with_it() {
    let origin = Origin::Message { name: "test.offline", values: vec![(0..6, Origin::Theirs)] };
    let offline = Shown::new("studio isn't answering".into(), origin.clone());
    assert_eq!(offline.capitalised().text(), "studio isn't answering");
    let around = Origin::Message { name: "test.why", values: vec![(0..22, origin)] };
    assert_eq!(
        Shown::new("studio isn't answering now".into(), around).capitalised().text(),
        "studio isn't answering now"
    );
    assert_eq!(Shown::from(Theirs::name("studio")).capitalised().text(), "studio");
}

#[test]
fn the_first_value_is_the_one_that_stands_first_wherever_the_language_puts_it() {
    let origin = Origin::Message { name: "test.on", values: vec![(8..11, Origin::Theirs), (0..5, Origin::Theirs)] };
    assert_eq!(Shown::new("build / api".into(), origin).first_value(), Some(0..5));
    assert_eq!(Shown::from(Theirs::name("no values")).first_value(), None);
}
