use super::atlas::{GlyphKey, Placed, Slot};
use super::instances::{device_box, raster_size};
use super::*;
use crate::model::layout::Rect;
use crate::ui::text::FontId;
use std::time::Duration;

/// A 13-pixel atlas: nine 3 × 3 glyphs, three shelves of three.
const SIDE: u32 = 13;

/// One frame of `glyphs` (each 3 × 3, glyph id `n` of font 0), built
/// as `draw` builds one: where each was drawn, `None` if it wasn't.
fn frame(packer: &mut Packer, glyphs: &[u16]) -> Vec<Option<(u32, u32)>> {
    frame_at(packer, glyphs, start())
}

/// When the tests' time begins: `frame`'s frames are all drawn then.
fn start() -> Instant {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// [`frame`], drawn at `now`.
fn frame_at(packer: &mut Packer, glyphs: &[u16], now: Instant) -> Vec<Option<(u32, u32)>> {
    build_frame(
        packer,
        |p| p,
        now,
        |p| {
            glyphs
                .iter()
                .map(|&g| {
                    let key = GlyphKey::Glyph(FontId(0), g, 52);
                    if let Some(known) = p.lookup(key) {
                        return known.map(|placed| (placed.u, placed.v));
                    }
                    let (u, v) = p.reserve(key, 3, 3)?;
                    p.set(key, Slot::Placed(Placed { left: 0, top: 0, w: 3, h: 3, u, v, colour: false }));
                    Some((u, v))
                })
                .collect()
        },
    )
}

#[test]
fn a_marks_box_is_whole_device_pixels_its_size_the_same_wherever_it_is() {
    // 12, 14 and 16 px at each scale the window may have.
    for (scale, sizes) in [(1.0, [12, 14, 16]), (1.25, [15, 18, 20]), (1.5, [18, 21, 24]), (2.0, [24, 28, 32])] {
        for (logical, device) in [12.0, 14.0, 16.0].into_iter().zip(sizes) {
            for x in [0.0, 10.3, 271.5, 1000.75] {
                let (dx, dy, w, h) = device_box(Rect::new(x, 7.0, logical, logical), scale, (0.0, 0.0));
                assert_eq!((w, h), (device, device), "{logical} px at {scale}× at x {x}");
                assert_eq!((dx.fract(), dy.fract()), (0.0, 0.0));
            }
        }
    }
    // Shifted by the offset (one pane drawn alone), then scaled.
    assert_eq!(device_box(Rect::new(110.0, 20.0, 14.0, 14.0), 1.25, (100.0, 10.0)), (13.0, 13.0, 18, 18));
    assert_eq!(device_box(Rect::new(0.0, 0.0, 0.0, 14.0), 2.0, (0.0, 0.0)).2, 0);
}

#[test]
fn a_full_atlas_starts_again_and_the_frame_is_built_again() {
    let mut p = Packer::new(SIDE);
    let first: Vec<u16> = (0..9).collect();
    assert!(frame(&mut p, &first).iter().all(Option::is_some));
    assert_eq!(p.cleared, 0, "nine fit");
    // Nine new ones: the atlas starts again and all of the frame's fit.
    let second: Vec<u16> = (9..18).collect();
    assert!(frame(&mut p, &second).iter().all(Option::is_some));
    assert_eq!((p.cleared, p.dropped), (1, 0));
}

#[test]
fn a_glyph_a_too_big_frame_dropped_is_drawn_once_a_frame_needs_fewer() {
    let mut p = Packer::new(SIDE);
    // Twelve at once: more than the atlas holds, so three are dropped.
    let many: Vec<u16> = (0..12).collect();
    let drawn = frame(&mut p, &many);
    let dropped: Vec<u16> = many.iter().zip(&drawn).filter(|(_, d)| d.is_none()).map(|(g, _)| *g).collect();
    assert_eq!(dropped.len(), 3, "{drawn:?}");
    assert_eq!(p.dropped, 3);

    // The same frame again, however often: no rebuild for it.
    let cleared = p.cleared;
    for _ in 0..5 {
        assert_eq!(frame(&mut p, &many), drawn);
    }
    assert_eq!(p.cleared, cleared, "a frame like the last doesn't start the atlas again");

    // The screen cleared and a dropped character typed: it's drawn.
    let typed = [dropped[0]];
    assert!(frame(&mut p, &typed)[0].is_some(), "a dropped glyph is drawn on a frame needing fewer");
    assert_eq!(p.cleared, cleared + 1, "one fresh start");
    for _ in 0..5 {
        assert!(frame(&mut p, &typed)[0].is_some());
    }
    assert_eq!(p.cleared, cleared + 1, "and only one");
}

#[test]
fn retries_for_dropped_glyphs_stay_bounded() {
    let mut p = Packer::new(SIDE);
    frame(&mut p, &(0..12).collect::<Vec<u16>>());
    let cleared = p.cleared;
    // Each frame needs one glyph fewer, still more than fit: one retry
    // each, and a frame needing as many as the last never retries.
    for n in [11, 10] {
        let fewer: Vec<u16> = (0..n).collect();
        let before = p.cleared;
        for _ in 0..3 {
            assert_eq!(frame(&mut p, &fewer).iter().filter(|d| d.is_some()).count(), 9);
        }
        assert_eq!(p.cleared - before, 1, "{n} glyphs");
    }
    assert_eq!(p.cleared - cleared, 2);
}

#[test]
fn frames_taking_turns_with_a_too_big_one_start_the_atlas_again_only_once() {
    // A too-big frame and a small one wanting a glyph it dropped, in
    // turns: the small one's fresh start would make the big one fill the
    // atlas and drop it again, every time.
    for small in [vec![6], (0..11).collect::<Vec<u16>>()] {
        let mut p = Packer::new(SIDE);
        let big: Vec<u16> = (0..12).collect();
        frame(&mut p, &big);
        let cleared = p.cleared;
        let mut retries = 0;
        for _ in 0..10 {
            frame(&mut p, &big);
            let before = p.cleared;
            frame(&mut p, &small);
            retries += p.cleared - before;
        }
        assert_eq!(retries, 1, "small frame of {}: one fresh start, not one a turn", small.len());
        assert!(p.cleared - cleared <= 2, "{} starts in 20 frames", p.cleared - cleared);

        // A real change (another small set wanting what was dropped) still gets its own.
        let changed: Vec<u16> = (6..9).collect();
        let before = p.cleared;
        assert!(frame(&mut p, &changed).iter().all(Option::is_some), "small frame of {}", small.len());
        assert_eq!(p.cleared - before, 1);
    }
}

#[test]
fn a_set_that_had_its_fresh_start_may_have_another_after_a_second() {
    let mut p = Packer::new(SIDE);
    let (big, small) = ((0..12).collect::<Vec<u16>>(), vec![6]);
    let t0 = start();
    frame_at(&mut p, &big, t0);
    // Its fresh start, then the big frame drops the glyph again.
    assert!(frame_at(&mut p, &small, t0)[0].is_some());
    frame_at(&mut p, &big, t0);
    let retried = |p: &mut Packer, at: Duration| {
        let before = p.cleared;
        let drawn = frame_at(p, &small, t0 + at)[0].is_some();
        assert_eq!(drawn, p.cleared != before, "drawn exactly when started again");
        drawn
    };
    assert!(!retried(&mut p, Duration::from_millis(999)), "not within the second");
    assert!(retried(&mut p, Duration::from_secs(1)), "once the second has passed");
    frame_at(&mut p, &big, t0 + Duration::from_secs(1));
    assert!(!retried(&mut p, Duration::from_millis(1500)), "then not for another second");
    assert!(retried(&mut p, Duration::from_millis(2000)));
    // At most one a second, however many frames take turns meanwhile.
    let mut starts = 0;
    for ms in (2001..3000).step_by(10) {
        frame_at(&mut p, &big, t0 + Duration::from_millis(ms));
        starts += u64::from(retried(&mut p, Duration::from_millis(ms + 5)));
    }
    assert_eq!(starts, 0);
}

#[test]
fn a_picture_past_its_share_of_the_atlas_is_rasterised_smaller_in_its_own_shape() {
    assert_eq!(raster_size(1440, 900), (1440, 900));
    assert_eq!(raster_size(2880, 1800), (1536, 960));
    assert_eq!(raster_size(800, 2560), (400, 1280));
    assert_eq!(raster_size(0, 0), (0, 0));
}

#[test]
#[ignore = "requires two graphics devices"]
fn remade_device_keeps_uploaded_surfaces() {
    let mut old = Gpu::new(wgpu::Instance::default(), None).unwrap();
    old.upload_surface(1, 1, 1, &[1, 2, 3, 255]);
    old.upload_surface(2, 1, 1, &[4, 5, 6, 255]);
    old.remove_surface(2);
    let mut new = Gpu::new(wgpu::Instance::default(), None).unwrap();
    new.remade(&old).unwrap();
    assert!(new.surfaces.bind_group(1).is_some());
    assert!(new.surfaces.bind_group(2).is_none());
    let mut scene = Scene { size: (10., 10.), ..Default::default() };
    scene.items.push(crate::ui::scene::Item::Surface { id: 1, rect: Rect::new(0., 0., 10., 10.), radius: 0. });
    let shot = new.shot(&scene, &mut Fonts::bundled(), 1., None).finish().unwrap().0;
    assert_eq!(image::load_from_memory(&shot).unwrap().into_rgba8()[(5, 5)].0, [3, 2, 1, 255]);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn gpu_uses_the_scene_clear_for_readability_and_drawing() {
    let mut gpu = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut scene = Scene { size: (10., 10.), clear: crate::model::theme::Rgba::rgb(40, 50, 60), ..Default::default() };
    scene.kind.behind = crate::model::layouts::window::Behind::SeeThrough;
    let shot = gpu.shot(&scene, &mut Fonts::bundled(), 1., None).finish().unwrap().0;
    assert_eq!(image::load_from_memory(&shot).unwrap().into_rgba8()[(5, 5)].0, [40, 50, 60, 255]);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn device_initialization_contains_invalid_allocations() {
    let gpu = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let invalid = gpu.device.limits().max_buffer_size + 1;
    assert!(Gpu::allocate(gpu.instance, gpu.adapter, gpu.device, gpu.queue, invalid).is_err());
}

#[test]
#[ignore = "requires a graphics adapter"]
fn animation_replays_with_only_the_chosen_texture_changed_and_shots_keep_frame_one() {
    use crate::model::look::{Fit, Paint, Picture, Plays};
    use crate::ui::look_assets::{
        Assets,
        animation::Player,
        tests::{picture, remove, upload},
    };
    use crate::ui::scene::{Ink, Item, Painted};
    use std::sync::Arc;
    let mut gpu = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut assets = Assets::default();
    let key = picture("moving");
    assets.plan(std::iter::once(&key), 32);
    let mut source = |color| {
        image::RgbaImage::from_pixel(4, 4, image::Rgba(color))
            .save_with_format(std::env::temp_dir().join(&key.source.path), image::ImageFormat::Png)
            .unwrap();
        upload(&mut assets, &gpu, &key)
    };
    let first = source([255, 0, 0, 255]);
    let next = source([0, 0, 255, 255]);
    remove(&key);
    let mut scene = Scene { size: (16., 8.), device_scale: 1., painted: 128., ..Default::default() };
    let picture = Picture {
        source: key.source.clone(),
        position: 1,
        plays: Plays::Always,
        fit: Fit::Tile,
        anchor: [0.5; 2],
        scale: 1.,
        opacity: 1.,
    };
    for position in [0, 1] {
        scene.items.push(Item::Paint(Arc::new(Painted {
            rect: Rect::new(8. * position as f32, 0., 8., 8.),
            corners: [0.; 4],
            ink: Ink::Layer(Arc::new(Paint::Image(Picture { position, ..picture.clone() }))),
            texture: Some(Arc::downgrade(&first)),
        })));
    }
    let target = replay_target(&gpu, 16);
    let view = target.create_view(&Default::default());
    let mut fonts = Fonts::bundled();
    let mut frame = gpu.moving_frame(&scene, &mut fonts, &view, &[]);
    gpu.change_picture(&mut frame, &Player::new(&picture, key, next)).unwrap();
    let png = gpu.shot(&scene, &mut fonts, 1., None).finish().unwrap().0;
    assert_eq!(image::load_from_memory(&png).unwrap().into_rgb8()[(12, 4)].0, [255, 0, 0]);
    assert!(gpu.replay(&frame, &view));
    let row = gpu.read_pixels(&target, wgpu::Origin3d::ZERO, 16, 1).pixels().unwrap();
    assert_eq!(&row[16..20], &[255, 0, 0, 255]);
    assert_eq!(&row[48..52], &[0, 0, 255, 255]);
}

fn replay_target(gpu: &Gpu, width: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("replay"),
        size: wgpu::Extent3d { width, height: 8, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

#[test]
#[ignore = "requires a graphics adapter"]
fn replay_rejects_a_resized_view_or_replaced_frost_targets() {
    use crate::ui::scene::{Ink, Item, Painted};
    let mut gpu = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut fonts = Fonts::bundled();
    let mut scene = Scene { size: (16., 8.), device_scale: 1., painted: 128., ..Default::default() };
    scene.items.push(Item::Snapshot([4., 0.]));
    scene.items.push(Item::Paint(std::sync::Arc::new(Painted {
        rect: Rect::new(0., 0., 16., 8.),
        corners: [0.; 4],
        ink: Ink::Frost(0),
        texture: None,
    })));
    let view = replay_target(&gpu, 16).create_view(&Default::default());
    let wider = replay_target(&gpu, 32).create_view(&Default::default());
    let frame = gpu.moving_frame(&scene, &mut fonts, &view, &[]);
    assert!(gpu.replay(&frame, &view));
    assert!(!gpu.replay(&frame, &wider));
    gpu.moving_frame(&scene, &mut fonts, &wider, &[]);
    gpu.moving_frame(&scene, &mut fonts, &view, &[]);
    assert!(!gpu.replay(&frame, &view));
    let frame = gpu.moving_frame(&scene, &mut fonts, &view, &[]);
    let buffer = frame.uniforms.clone().unwrap();
    gpu.recycle_frame(frame);
    let frame = gpu.moving_frame(&scene, &mut fonts, &view, &[]);
    assert_eq!(frame.uniforms.as_ref(), Some(&buffer));
    gpu.forget_window(None);
    gpu.moving_frame(&scene, &mut fonts, &view, &[]);
    assert!(!gpu.replay(&frame, &view));
}
