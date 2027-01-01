use super::Hit;
use super::controls::{Choice, chips};
use super::field::column_at;
use crate::model::keymap::Platform;
use crate::model::layout::Rect;
use crate::model::quick_actions::{Placed, RowAt, Surface};
use crate::model::snippets::Input;
use crate::model::theme::Theme;
use crate::ui::canvas::Canvas;
use crate::ui::scene::{Look, Scene};
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;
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

/// Where the surfaces' chips are, with those of `on` picked.
fn chip_places(on: &[Surface]) -> Vec<Rect> {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Other,
        focused: true,
        hover: None,
        hover_in: None,
        pointer: (-1.0, -1.0),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    let (mut s, mut fonts) = (Scene::default(), Fonts::bundled());
    let mut c = Canvas { s: &mut s, look: &look, fonts: &mut fonts };
    let choice = |surface: Surface| Choice {
        words: surface.label().into(),
        label: surface.label().into(),
        hit: Some(Hit::ShowOn(surface)),
        on: on.contains(&surface),
    };
    chips(&mut c, Rect::new(0.0, 0.0, 284.0, 0.0), Surface::UI_ORDER.map(choice).into());
    s.hits.iter().map(|h| h.rect).collect()
}

#[test]
fn picking_a_surface_moves_no_other() {
    assert_eq!(chip_places(&[]), chip_places(&[Surface::TopBar, Surface::Pin]));
}
