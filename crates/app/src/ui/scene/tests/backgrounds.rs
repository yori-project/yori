use super::*;
use crate::model::look::Paint;
use crate::ui::dressed::Dressed;
use std::sync::Arc;

fn dressed() -> Dressed {
    let theme = Theme::dark();
    Dressed {
        active: None,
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
        position: 0,
        plays: crate::model::look::Plays::Always,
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

#[test]
fn tiny_layers_spend_device_pixels_and_commands() {
    let mut d = dressed();
    d.backgrounds.panes = Some(vec![gradient(); 64]);
    with_look(Some(&d), |look, _| {
        for (side, count) in [(1., 2), (800., 65)] {
            let mut scene = Scene { size: (side, side), ..Default::default() };
            for _ in 0..count {
                scene.pane_card(look, Rect::new(0.49, 0., 0.02, 1.), false);
            }
            assert!(scene.over_budget, "{side}");
            assert_eq!(scene.items.iter().filter(|i| matches!(i, Item::Paint(_))).count(), (count - 1) * 64);
        }
    });
}

#[test]
fn empty_geometry_spends_nothing() {
    let mut d = dressed();
    d.backgrounds.panes = Some(vec![gradient()]);
    d.backgrounds.pane_edges.blur = Some(8.);
    with_look(Some(&d), |look, _| {
        let mut scene = Scene { size: (40., 40.), ..Default::default() };
        scene.pane_card(look, Rect::new(0., 0., 0., 10.), false);
        assert!(scene.items.is_empty());
    });
}

#[test]
fn all_pipelines_limit_corners_to_half_the_short_side() {
    use crate::model::look::boxes::{Border, Shadow};
    let mut d = dressed();
    let color = Rgba::rgb(1, 2, 3);
    d.backgrounds.panes = Some(vec![Arc::new(Paint::Color(color)), gradient()]);
    let edges = &mut d.backgrounds.pane_edges;
    edges.border = Some(Border { width: 1., color });
    edges.shadow = Some(vec![Shadow { offset: [0.; 2], blur: 4., spread: 0., color }]);
    for r in [10000., 4.] {
        d.backgrounds.pane_edges.corners = Some([Some(10000.), Some(r), Some(10000.), Some(10000.)]);
        with_look(Some(&d), |look, _| {
            let mut scene = Scene { size: (100., 80.), ..Default::default() };
            scene.pane_card(look, Rect::new(0., 0., 100., 80.), false);
            assert_eq!(scene.items.len(), 4);
            for item in &scene.items {
                match item {
                    Item::Paint(p) => assert_eq!(p.corners, [40., r.min(40.), 40., 40.]),
                    Item::Rect { radius, .. } => assert_eq!(*radius, 40.),
                    _ => panic!(),
                }
            }
        });
    }
}
