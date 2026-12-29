use super::*;
use crate::model::look::Paint;
use crate::ui::dressed::Dressed;
use std::sync::Arc;

fn dressed() -> Dressed {
    let theme = Theme::dark();
    Dressed { person: theme.clone(), theme, backgrounds: Default::default(), pictures: Default::default() }
}

#[test]
fn s251_sixty_four_pane_backgrounds_share_one_window_budget() {
    let mut d = dressed();
    let layer = Arc::new(Paint::Color(Rgba::rgb(1, 2, 3)));
    d.backgrounds.panes = Some(vec![layer; 64]);
    with_look(Some(&d), |look, _| {
        let mut s = Scene { size: (800., 800.), ..Default::default() };
        for i in 0..64 {
            s.pane_background(look, Rect::new((i % 8) as f32 * 100., (i / 8) as f32 * 100., 100., 100.));
        }
        assert_eq!(s.items.len(), 4096);
        assert!(!s.over_budget);
        s.pane_background(look, Rect::new(0., 0., 1., 1.));
        assert!(s.over_budget);
        assert_eq!(s.items.len(), 4096);
    });
}

#[test]
fn the_sidebar_clips_rows_and_never_repaints_the_desk_on_a_picture() {
    let w = workspace(true);
    let mut d = dressed();
    let desk = d.theme.chrome.as_ref().unwrap().desk;
    let plain = scene(&w);
    let strips = |s: &Scene| {
        s.items
            .iter()
            .filter(|item| matches!(item,Item::Rect{fill,rect,..} if *fill==desk && rect.x<260. && rect.w<=260.))
            .count()
    };
    assert!(strips(&plain) > 0);
    d.backgrounds.root = Some(vec![Arc::new(Paint::Image(crate::model::look::Picture {
        path: "sky.png".into(),
        fit: crate::model::look::Fit::Cover,
        anchor: [0.5; 2],
        scale: 1.,
        opacity: 1.,
    }))]);
    let picture = scene_in(&w, Some(&d));
    assert_eq!(strips(&picture), 0);
    assert!(picture.items.iter().any(|i| matches!(i,Item::Clip(Some(r)) if r.x<260.&&r.w<=260.)));
}
