use super::Hit;
use super::field::column_at;
use crate::model::quick_actions::{Placed, RowAt};
use crate::model::snippets::Input;
use winit::window::CursorIcon;

#[test]
fn a_press_puts_the_caret_before_the_nearest_character() {
    let wide = |text: &str| text.chars().count() as f32 * 10.0;
    let mut input = Input::new("abcdef");
    input.editor.click(0, 0, false, false);
    assert_eq!(column_at(&input, 24.0, 100.0, wide), 2);
    assert_eq!(column_at(&input, 900.0, 100.0, wide), 6);
    // Scrolled so its end shows: 26 of it are in view, from the fifth.
    input.editor.click(0, 6, false, false);
    assert_eq!(column_at(&input, 0.0, 24.0, wide), 4);
}

#[test]
fn what_is_dragged_and_typed_in_says_so() {
    let row = Placed::parse("agent:codex").map(RowAt::top).map(Hit::Row).unwrap();
    assert!(row.draggable() && row.cursor() == CursorIcon::Pointer);
    assert!(Hit::SearchField.cursor() == CursorIcon::Text && !Hit::SearchField.draggable());
    assert_eq!(Hit::MenuOutside.cursor(), CursorIcon::Default);
}
