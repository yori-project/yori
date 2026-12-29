//! What the window says fits in it, in every language the app has.

use super::*;
use crate::language::Tag;
use crate::model::settings::UI_FONT_SIZES;
use crate::ui::scene::Item;

fn notice(languages: Languages) -> Notice {
    Notice {
        languages: Arc::new(languages),
        theme: Theme::dark(),
        ui_size: 13.0,
        fonts: Fonts::bundled(),
        background: true,
        open: None,
        button: Rect::default(),
        pointer: (-1.0, -1.0),
        failed: None,
    }
}

#[test]
fn what_it_says_is_above_its_button_in_every_language_and_text_size() {
    let sizes = [UI_FONT_SIZES.0, USUAL_TEXT, UI_FONT_SIZES.1];
    for (tag, ui_size) in ["en", "ja"].into_iter().flat_map(|tag| sizes.map(|size| (tag, size))) {
        let mut notice = notice(Languages::choose(&Tag::parse(tag).unwrap(), &[]).unwrap());
        notice.ui_size = ui_size;
        let scene = notice.words();
        let texts: Vec<(f32, f32, String)> = scene
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { x, baseline, text, face, size, .. } => {
                    Some((x + notice.fonts.measure(*face, *size, text.text()), *baseline, text.text().to_string()))
                }
                _ => None,
            })
            .collect();
        let (said, label) = texts.split_at(texts.len() - 1);
        assert!(said.len() >= 2 && notice.button.contains(notice.button.x + 1.0, label[0].1), "{texts:?}");
        for (right, baseline, words) in said {
            assert!(*right <= scene.size.0 && *baseline < notice.button.y, "{tag} at {ui_size}: {words}");
        }
    }
}

#[test]
fn a_click_closes_it_only_on_its_button() {
    let mut notice = notice(Languages::choose(&Tag::english(), &[]).unwrap());
    notice.words();
    let click = WindowEvent::MouseInput {
        device_id: winit::event::DeviceId::dummy(),
        state: ElementState::Released,
        button: MouseButton::Left,
    };
    assert!(!notice.closes(&click));
    notice.pointer = (notice.button.x + 2.0, notice.button.y + 2.0);
    assert!(notice.closes(&click));
    assert!(notice.closes(&WindowEvent::CloseRequested));
}
