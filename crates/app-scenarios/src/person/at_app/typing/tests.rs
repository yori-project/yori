//! Tests of what can be typed at the app and what is pressed instead.

use super::untypable;

#[test]
fn a_control_character_is_never_typed_at_the_app_but_pressed() {
    assert_eq!(untypable("echo hi\r\tdone\n$((6*7)) é"), None);
    let why = untypable("\x03stty sane\r").expect("Ctrl+C refused");
    assert!(why.contains("'\\u{3}'") && why.contains("presses(\"ctrl-c\")"), "{why}");
    assert!(untypable("\x1b[A").unwrap().contains("presses(\"Escape\")"));
    assert!(untypable("\x7f").unwrap().contains("presses(\"Backspace\")"));
    assert!(untypable("\u{85}").unwrap().contains("presses(\"its key\")"));
}
