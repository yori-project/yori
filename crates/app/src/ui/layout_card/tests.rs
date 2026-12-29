use super::*;
use crate::language::Languages;
use crate::model::keymap::Platform;
use crate::model::layout_card::{Asked, CardAbout};
use crate::model::theme::Theme;
use crate::ui::terminal::Terminals;

/// `card` drawn in a window of `size`.
fn drawn(card: &LayoutCard, size: (f32, f32)) -> Scene {
    let theme = Theme::dark();
    let look = Look {
        languages: &Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover: None,
        hover_in: None,
        pointer: (-1.0, -1.0),
        terminals: &Terminals::default(),
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    let mut fonts = Fonts::load("Menlo").expect("fonts");
    let mut scene = Scene { size, ..Scene::default() };
    draw(&mut scene, card, &look, &mut fonts);
    scene
}

#[test]
fn the_card_is_at_the_foot_with_every_button_in_it_in_any_window() {
    let about = CardAbout::NoPlace(Asked::page(Some("https://example.com")));
    let card = LayoutCard { layout: "work".into(), text: None, about };
    for size in [(1440.0, 900.0), (260.0, 500.0)] {
        let scene = drawn(&card, size);
        let at = |hit| scene.hits.iter().find(|h| h.target == Target::LayoutCard(hit)).expect("drawn").rect;
        let whole = at(Hit::Card);
        assert_eq!(whole.bottom(), size.1 - FROM_EDGE);
        let buttons = [Hit::Close, Hit::Reset, Hit::CopyForAgent, Hit::OpenOutside].map(at);
        for (i, button) in buttons.iter().enumerate() {
            assert!(button.x >= whole.x && button.right() <= whole.right() && button.bottom() < whole.bottom());
            let over = |other: &Rect| button.x < other.right() && other.x < button.right() && button.y < other.bottom();
            assert!(
                !buttons[..i].iter().any(|other| over(other) && other.y < button.bottom()),
                "{size:?}: {buttons:?}"
            );
        }
    }
}
