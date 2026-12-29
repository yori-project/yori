use super::*;
use crate::model::look::Paint;
use crate::ui::dressed::Dressed;
use std::sync::Arc;

fn dressed() -> Dressed {
    let theme = Theme::dark();
    Dressed {
        sizes: Default::default(),
        root_id: None,
        nodes: Default::default(),
        person: theme.clone(),
        theme,
        backgrounds: Default::default(),
        pictures: Default::default(),
    }
}

#[test]
fn s251_sixty_four_pane_backgrounds_share_one_window_budget() {
    let mut d = dressed();
    let layer = gradient();
    d.backgrounds.panes = Some(vec![layer; 64]);
    with_look(Some(&d), |look, _| {
        let mut s = Scene { size: (800., 800.), ..Default::default() };
        for i in 0..64 {
            s.pane_card(look, Rect::new((i % 8) as f32 * 100., (i / 8) as f32 * 100., 100., 100.), false);
        }
        assert_eq!(s.items.iter().filter(|i| matches!(i, Item::Paint(_))).count(), 4096);
        assert!(!s.over_budget);
        s.pane_card(look, Rect::new(0., 0., 1., 1.), false);
        assert!(s.over_budget);
        assert_eq!(s.items.iter().filter(|i| matches!(i, Item::Paint(_))).count(), 4096);
    });
}

fn gradient() -> Arc<Paint<Rgba>> {
    Arc::new(Paint::Gradient(crate::model::look::Gradient {
        shape: crate::model::look::Shape::Linear(90.),
        opacity: 1.,
        stops: vec![(0., Rgba::rgb(255, 0, 0)), (1., Rgba::rgb(0, 0, 255))],
    }))
}

#[test]
#[ignore = "requires a graphics adapter"]
fn s251_full_gradient_workload_draws_with_aligned_dynamic_offsets() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut d = dressed();
    d.theme.pane.radius = 0.;
    d.backgrounds.panes = Some(vec![gradient(); 64]);
    with_look(Some(&d), |look, fonts| {
        let mut scene = Scene { size: (128., 128.), ..Default::default() };
        for i in 0..64 {
            scene.pane_card(look, Rect::new((i % 8) as f32 * 16., (i / 8) as f32 * 16., 16., 16.), false);
        }
        for _ in 0..2 {
            let bytes = gpu.shot(&scene, fonts, 1., None).finish().unwrap().0;
            assert!(!gpu.paint_failed());
            let pixels = image::load_from_memory(&bytes).unwrap().into_rgba8();
            for i in 0..64 {
                let (x, y) = ((i % 8) * 16, (i / 8) * 16 + 8);
                assert!(pixels[(x + 2, y)][0] > 180 && pixels[(x + 14, y)][2] > 180);
            }
        }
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
        source: crate::model::look::Source::new("sky.png".into(), 0.),
        fit: crate::model::look::Fit::Cover,
        anchor: [0.5; 2],
        scale: 1.,
        opacity: 1.,
    }))]);
    let picture = scene_in(&w, Some(&d));
    assert_eq!(strips(&picture), 0);
    assert!(picture.items.iter().any(|i| matches!(i,Item::Clip(Some(r)) if r.x<260.&&r.w<=260.)));
}
