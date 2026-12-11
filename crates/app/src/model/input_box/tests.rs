use super::*;

fn press(key: &'static str, text: &'static str) -> BoxPress<'static> {
    BoxPress { key: Some(key), text, shift: false, modified: false, dead: false, stroke: Stroke::Press }
}

fn repeat(key: &'static str, text: &'static str, taken: bool) -> BoxPress<'static> {
    BoxPress { stroke: Stroke::Repeat { taken }, ..press(key, text) }
}

fn modified(key: &'static str, text: &'static str) -> BoxPress<'static> {
    BoxPress { modified: true, ..press(key, text) }
}

fn shifted(key: &'static str) -> BoxPress<'static> {
    BoxPress { shift: true, ..press(key, "") }
}

fn written(b: &InputBox) -> (&str, usize) {
    (b.text().text(), b.text().caret())
}

#[test]
fn it_opens_and_closes_and_keeps_its_text() {
    let mut b = InputBox::default();
    assert!(!b.is_open());
    b.toggle();
    b.type_text("fix the tests");
    b.toggle();
    assert!(!b.is_open());
    b.toggle();
    assert_eq!(written(&b), ("fix the tests", 13));
}

#[test]
fn text_and_editing_keys_are_the_boxes() {
    let mut b = InputBox::default();
    for (key, text) in [("h", "h"), ("e", "e"), ("o", "o"), ("left", ""), ("l", "l"), ("end", ""), ("space", " ")] {
        assert_eq!(b.key(press(key, text)), BoxKey::Took, "{key}");
    }
    assert_eq!(written(&b), ("helo ", 5));
    assert_eq!(b.key(shifted("enter")), BoxKey::Took);
    assert_eq!(b.key(press("backspace", "\u{8}")), BoxKey::Took);
    assert_eq!(b.key(press("home", "")), BoxKey::Took);
    assert_eq!(b.key(press("delete", "")), BoxKey::Took);
    assert_eq!(written(&b), ("elo ", 0));
}

#[test]
fn shift_enter_starts_a_new_line_even_in_an_empty_box() {
    let mut b = InputBox::default();
    assert_eq!(b.key(shifted("enter")), BoxKey::Took);
    b.type_text("second");
    assert_eq!(written(&b), ("\nsecond", 7));
}

#[test]
fn enter_sends_what_is_written_and_empties_the_box() {
    let mut b = InputBox::default();
    b.toggle();
    b.type_text("explain this\nin short");
    assert_eq!(b.key(press("enter", "\r")), BoxKey::Send);
    assert_eq!(b.text().text(), "explain this\nin short", "a key only asks; the send takes it");
    assert_eq!(b.take_to_send(), "explain this\nin short");
    assert_eq!(written(&b), ("", 0));
    assert!(b.is_open(), "the box stays open for the next prompt");
}

#[test]
fn blanks_send_only_the_enter() {
    let mut b = InputBox::default();
    b.type_text("   ");
    assert_eq!(b.key(press("enter", "\r")), BoxKey::Send);
    assert_eq!(b.take_to_send(), "");
    assert_eq!(written(&b), ("", 0));
}

#[test]
fn with_the_box_empty_enter_and_the_editing_keys_are_the_programs() {
    let mut b = InputBox::default();
    for key in ["enter", "backspace", "delete", "left", "right", "home", "end"] {
        assert_eq!(b.key(press(key, "")), BoxKey::Program, "{key}");
    }
}

#[test]
fn every_other_key_is_the_programs_with_text_written_or_not() {
    let mut b = InputBox::default();
    for written in ["", "draft"] {
        b.take_to_send();
        b.type_text(written);
        for (key, text) in [("escape", "\u{1b}"), ("tab", "\t"), ("up", ""), ("down", ""), ("f1", ""), ("c", "")] {
            assert_eq!(b.key(press(key, text)), BoxKey::Program, "{key} with {written:?}");
        }
        assert_eq!(b.text().text(), written, "nothing typed into the box");
    }
}

#[test]
fn control_characters_never_go_in() {
    let mut b = InputBox::default();
    assert_eq!(b.key(press("c", "\u{3}")), BoxKey::Program);
    b.type_text("a\u{1b}[1mb\r\nc");
    assert_eq!(b.text().text(), "a[1mb\nc");
}

#[test]
fn a_held_key_stays_with_whoever_took_its_press() {
    let mut b = InputBox::default();
    b.type_text("ab");
    assert_eq!(b.key(press("backspace", "")), BoxKey::Took);
    assert_eq!(b.key(repeat("backspace", "", true)), BoxKey::Took);
    assert_eq!(b.text().text(), "");
    assert_eq!(b.key(repeat("backspace", "", true)), BoxKey::Took, "held back: never the program's line");
    b.type_text("go");
    assert_eq!(b.key(press("enter", "")), BoxKey::Send);
    b.take_to_send();
    assert_eq!(b.key(repeat("enter", "", true)), BoxKey::Took, "a held Enter sends once");
    assert_eq!(b.key(repeat("a", "a", false)), BoxKey::Program, "the program took its press");
    assert_eq!(b.text().text(), "");
}

#[test]
fn keys_with_ctrl_super_or_alt_are_the_programs() {
    let mut b = InputBox::default();
    b.type_text("draft");
    for (key, text) in [("b", "b"), ("left", ""), ("backspace", ""), ("enter", "")] {
        assert_eq!(b.key(modified(key, text)), BoxKey::Program, "{key}");
    }
    assert_eq!(written(&b), ("draft", 5));
}

#[test]
fn a_dead_key_is_held_back_and_types_nothing() {
    let mut b = InputBox::default();
    assert_eq!(b.key(BoxPress { dead: true, ..press("quote", "") }), BoxKey::Took);
    assert_eq!(b.text().text(), "");
}

#[test]
fn line_keys_edit_the_box_only_while_it_holds_text() {
    let mut b = InputBox::default();
    assert!(!b.line_key(LineKey::Start));
    b.type_text("one\ntwo three");
    assert!(b.line_key(LineKey::Start));
    assert_eq!(b.text().caret(), 4);
    assert!(b.line_key(LineKey::End));
    assert!(b.line_key(LineKey::DeleteToStart));
    assert_eq!(written(&b), ("one\n", 4));
}

#[test]
fn what_went_nowhere_is_written_again_unless_something_new_is() {
    let mut b = InputBox::default();
    b.type_text("first");
    b.take_to_send();
    b.not_delivered();
    assert_eq!(b.text().text(), "first");
    b.take_to_send();
    b.type_text("second");
    b.not_delivered();
    assert_eq!(b.text().text(), "second");
    b.not_delivered();
    assert_eq!(b.text().text(), "second", "only once");
}

#[test]
fn a_paste_too_big_for_the_box_is_left_out_whole() {
    let mut b = InputBox::default();
    assert!(!b.type_text(&"x".repeat(20 << 10)));
    assert_eq!(b.text().text(), "");
    assert!(b.type_text("fits"));
}
