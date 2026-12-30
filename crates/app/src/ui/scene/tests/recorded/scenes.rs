//! The same frames: every item and hit of each case, in order.

use super::app::{Drawer, Pointed, named};
use super::{cases, fixture, kept};
use crate::model::files::InTree;
use crate::model::layout::Rect;
use crate::ui::files::{Editing, InlineEntryField, NewEntryField};
use crate::ui::scene::{Scene, Target};
use crate::ui::sidebar_drop::DropHighlight;
use std::fmt::Write as _;

/// `scene`, a line for each item and each hit.
#[derive(Debug, PartialEq)]
struct Recording {
    clear: crate::model::theme::Rgba,
    text: String,
}

impl Recording {
    // The original files predate explicit recording of the desk. Check
    // its recorded theme colour separately to keep those bytes intact.
    fn legacy(self, case: &cases::Case) -> String {
        use crate::model::theme::Rgba;
        let expected = match case.theme.name.as_str() {
            "Yori Light" => Rgba::rgb(0xe2, 0xe3, 0xe7),
            "Yori Dark" | "Roomy" => Rgba::rgb(9, 9, 11),
            other => panic!("missing recorded clear for {other}"),
        };
        assert_eq!(self.clear, expected, "{}", case.name);
        self.text
    }
}

fn written(scene: &Scene) -> Recording {
    let mut out = String::new();
    for item in &scene.items {
        writeln!(out, "{item:?}").unwrap();
    }
    for hit in &scene.hits {
        writeln!(out, "{:?} {} {:?}", hit.rect, named(&hit.target), hit.label.text()).unwrap();
    }
    Recording { clear: scene.clear, text: out }
}

#[test]
#[ignore = "compares with the T5x.3 baseline in YORI_RECORDED"]
fn every_window_is_drawn_as_it_was_recorded() {
    let mut differences = Vec::new();
    for case in cases::all() {
        let mut w = case.window();
        let mut drawer = Drawer::new(case.theme.clone(), &mut w);
        let mut text = written(&drawer.frame(&mut w, Pointed::default())).legacy(&case);
        // A panel with no room closes as it is measured, saying why: the
        // frame that closes it, then the one after, where it differs.
        let next = written(&drawer.frame(&mut w, Pointed::default())).legacy(&case);
        if next != text {
            text.push_str("the next frame\n");
            text.push_str(&next);
        }
        differences.extend(kept::same_as_recorded(&format!("scenes/{}", case.name), &text).err());
    }
    kept::none_differ(differences);
}

/// What the pointer and an open field change among the sidebar's rows.
#[test]
#[ignore = "compares with the T5x.3 baseline in YORI_RECORDED"]
fn a_sidebar_being_pointed_at_and_edited_is_drawn_as_it_was_recorded() {
    let here = fixture::this_machine();
    let field = InlineEntryField { text: "new", caret: 3, selected: false, error: None };
    let new_entry = NewEntryField { machine: &here, pin: None, parent: "photos", folder: true, field };
    let onto = DropHighlight::Entry(InTree { machine: here.clone(), pin: None, path: "photos".into() });
    let line = Some(Rect::new(16.0, 299.0, 234.0, 2.0));
    let pointed = [
        ("hovered-machine", Pointed { hover: Some(Target::Machine(here.clone())), files: Editing::default() }),
        ("hovered-toggle", Pointed { hover: Some(Target::ToggleSidebar), files: Editing::default() }),
        ("new-folder", Pointed { hover: None, files: Editing { new_entry: Some(new_entry), ..Editing::default() } }),
        (
            "dragged-over",
            Pointed { hover: None, files: Editing { drop_highlight: Some(&onto), line, ..Editing::default() } },
        ),
    ];
    let mut differences = Vec::new();
    for case in cases::all()
        .into_iter()
        .filter(|c| ["scrolled-yori-dark", "many-agents-rail-yori-dark"].contains(&c.name.as_str()))
    {
        for (name, pointed) in &pointed {
            let mut w = case.window();
            let mut drawer = Drawer::new(case.theme.clone(), &mut w);
            let pointed = Pointed { hover: pointed.hover.clone(), files: pointed.files.clone() };
            let scene = drawer.frame(&mut w, pointed);
            let name = format!("scenes/{name}-{}", case.name);
            differences.extend(kept::same_as_recorded(&name, &written(&scene).legacy(&case)).err());
        }
    }
    kept::none_differ(differences);
}

#[test]
fn layout_reset_restores_the_entire_recorded_frame() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    let before = written(&drawer.frame(&mut w, Pointed::default()));
    let text =
        r##"{"format":1,"root":{"type":"panes","look":{"background":"#123456","colors":{"ui.pane":"#aabbcc"}}}}"##;
    select(&mut w, text);
    assert_ne!(written(&drawer.frame(&mut w, Pointed::default())), before);
    w.reset_layout();
    assert_eq!(written(&drawer.frame(&mut w, Pointed::default())), before);
}

pub(super) fn select(w: &mut crate::model::workspace::Workspace, text: &str) {
    use crate::model::layouts::{Found, read};
    let mut found = Found { names: vec!["hills".into()], files: Vec::new() };
    w.layouts_read(found.clone());
    w.switch_layout("hills").unwrap();
    found.use_only(w.layouts_in_use());
    let entry = found.files.iter_mut().find(|f| f.name == "hills").unwrap();
    entry.folder = Some(crate::config::layout_files::test_folder());
    entry.text = Some(text.into());
    entry.says = read(text).map(std::sync::Arc::new);
    w.layouts_read(found);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn picture_reset_restores_clear_items_hits_and_pixels() {
    use crate::ui::{
        look_assets::tests::{picture, remove},
        scene::Item,
    };
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    let plain = drawer.frame(&mut w, Pointed::default());
    let pixels = gpu.shot(&plain, &mut drawer.fonts, 1., None).finish().unwrap().0;
    assert_eq!(gpu.layout_pipelines(), (0, 0));
    let key = picture("recorded");
    let layout = include_str!("../../../../model/layouts/tests/every-look.json").replace("sky.png", &key.source.path);
    select(&mut w, &layout);
    drawer.resolve(&w);
    drawer.dressing.load_pictures(&gpu);
    remove(&key);
    let dressed = drawer.frame(&mut w, Pointed::default());
    assert_ne!(written(&plain), written(&dressed));
    assert!(dressed.items.iter().any(|item| matches!(item,Item::Paint(p) if p.texture.is_some())));
    assert_ne!(pixels, gpu.shot(&dressed, &mut drawer.fonts, 1., None).finish().unwrap().0);
    assert!(!gpu.paint_failed());
    assert_eq!(dressed.items.iter().filter(|item| matches!(item, Item::Snapshot(_))).count(), 2);
    assert_eq!(gpu.layout_pipelines(), (1, 1));
    w.reset_layout();
    let reset = drawer.frame(&mut w, Pointed::default());
    assert_eq!(written(&plain), written(&reset));
    assert_eq!(pixels, gpu.shot(&reset, &mut drawer.fonts, 1., None).finish().unwrap().0);
    assert_eq!(gpu.layout_pipelines(), (0, 0));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn boxes_have_inside_borders_independent_corners_and_hollow_shadows() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    w.win_mut().window = (400., 300.);
    let layout = r##"{"format":1,"root":{"type":"row","look":{"background":"#FFFFFF"},"padding":40,"children":[
        {"type":"empty","look":{"background":"none","corners":{"top-left":60,"bottom-right":50},
        "border":{"width":6,"color":"#FF0000"},"shadow":{"x":12,"y":16,"spread":6,"blur":8,"color":"#000000"}}}
    ]}}"##;
    select(&mut w, layout);
    // Dismiss the missing-tabs notice before sampling the lower corners.
    w.win_mut().layout_notice = None;
    for scale in [1, 2] {
        let scene = drawer.frame(&mut w, Pointed::default());
        let png = gpu.shot(&scene, &mut drawer.fonts, scale as f32, None).finish().unwrap().0;
        let image = image::load_from_memory(&png).unwrap().into_rgb8();
        let at = |x: u32, y: u32| image[(x * scale, y * scale)].0;
        assert_eq!(at(200, 150), [255; 3], "no shadow through the middle");
        assert_eq!(at(42, 42), [255; 3]);
        assert_eq!(at(357, 42), [255, 0, 0]);
        assert_eq!(at(42, 257), [255, 0, 0]);
        assert_ne!(at(357, 257), [255, 0, 0]);
        assert_eq!(at(200, 42), [255, 0, 0]);
        assert_eq!(at(200, 39), [255; 3]);
        assert!(at(366, 150)[0] < 80);
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn frost_blurs_only_the_backdrop_inside_the_box() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    w.win_mut().window = (400., 300.);
    select(
        &mut w,
        r##"{"format":1,"root":{"type":"row","padding":40,"look":{"background":
        {"gradient":"linear","angle":90,"stops":[{"color":"#000000","at":0.5},{"color":"#FFFFFF","at":0.5}]}},
        "children":[{"type":"empty","look":{"blur-behind":20}}]}}"##,
    );
    for scale in [1, 2, 1] {
        let scene = drawer.frame(&mut w, Pointed::default());
        let png = gpu.shot(&scene, &mut drawer.fonts, scale as f32, None).finish().unwrap().0;
        let image = image::load_from_memory(&png).unwrap().into_rgb8();
        let at = |x: u32, y: u32| image[(x * scale, y * scale)][0];
        assert!(at(198, 15) < 2 && at(202, 15) > 253);
        assert!(at(198, 150) > 30 && at(202, 150) < 225, "{} {}", at(198, 150), at(202, 150));
        assert!(at(70, 150) < 2 && at(330, 150) > 253);
        let region = Rect::new(200., 80., 100., 80.);
        let part = gpu.shot(&scene, &mut drawer.fonts, scale as f32, Some(region)).finish().unwrap().0;
        let cropped = image::imageops::crop_imm(&image, 200 * scale, 80 * scale, 100 * scale, 80 * scale).to_image();
        assert!(image::load_from_memory(&part).unwrap().into_rgb8() == cropped);
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn an_outer_focused_border_wins_on_only_the_keyboard_pane() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    select(
        &mut w,
        r##"{"format":1,"root":{"type":"column","look":{"each-pane":{
        "focused":{"border":{"width":5,"color":"#00FF00"}}}},"children":[
        {"type":"panes","look":{"each-pane":{"border":{"width":5,"color":"#FF0000"}}}}]}}"##,
    );
    w.set_screen_setup(crate::model::pane::ScreenSetup {
        colors: drawer.theme.look.default_colors(),
        ..Default::default()
    });
    let scene = drawer.frame(&mut w, Pointed::default());
    let png = gpu.shot(&scene, &mut drawer.fonts, 1., None).finish().unwrap().0;
    let image = image::load_from_memory(&png).unwrap().into_rgb8();
    assert_eq!(w.pane_rects().len(), 2);
    for (id, r) in w.pane_rects() {
        let pixel = image[(r.x as u32 + 2, (r.y + r.h * 0.5) as u32)].0;
        assert_eq!(pixel, if Some(id) == scene.keyboard { [0, 255, 0] } else { [255, 0, 0] });
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn one_picture_can_be_sharp_and_soft_in_two_blocks() {
    use crate::ui::look_assets::tests::{picture, remove};
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let key = picture("edge");
    std::fs::write(
        std::env::temp_dir().join(&key.source.path),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
        <rect width="200" height="200"/><rect x="100" width="100" height="200" fill="#ffffff"/></svg>"##,
    )
    .unwrap();
    let mut w = fixture::window();
    w.win_mut().window = (400., 200.);
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    let layout = r#"{"format":1,"root":{"type":"row","padding":0,"children":[
        {"type":"empty","look":{"background":{"image":"edge.svg","fit":"stretch"}}},
        {"type":"empty","gap":0,"look":{"background":{"image":"edge.svg","fit":"stretch","blur":0.2}}}
    ]}}"#
        .replace("edge.svg", &key.source.path);
    select(&mut w, &layout);
    drawer.resolve(&w);
    drawer.dressing.load_pictures(&gpu);
    remove(&key);
    let scene = drawer.frame(&mut w, Pointed::default());
    for scale in [1, 2] {
        let png = gpu.shot(&scene, &mut drawer.fonts, scale as f32, None).finish().unwrap().0;
        let pixels = image::load_from_memory(&png).unwrap().into_rgb8();
        let at = |x: u32| pixels[(x * scale, 100 * scale)][0];
        assert_eq!((at(95), at(105)), (0, 255));
        assert!(at(295) > 50 && at(305) < 210);
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn glass_over_a_picture_in_both_lights() {
    use crate::model::theme::Theme;
    use crate::ui::look_assets::tests::{picture, remove};
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let key = picture("lake");
    std::fs::write(std::env::temp_dir().join(&key.source.path), include_str!("lake.svg")).unwrap();
    let layout=r##"{"format":1,"root":{"type":"column","padding":54,"look":{
        "background":[{"image":"lake.svg"},{"dark":"#12173355","light":"#FFF6D322"}],
        "sizes":{"pane.gap":32,"pane.padding_x":26,"pane.padding_y":20,"pane.bar_height":48},
        "each-pane":{"corners":26,"blur-behind":22,
          "background":{"dark":"#12152A90","light":"#F4FAFF92"},
          "border":{"width":1,"color":"#FFFFFF88"},
          "shadow":{"y":14,"blur":30,"color":"#0E193C80"},
          "focused":{"border":{"width":2,"color":{"dark":"#A4FAFA","light":"#FFFFFF"}},
          "shadow":[{"y":12,"blur":34,"color":"#10245199"},{"blur":22,"spread":2,"color":"#68EDFFBB"}]}}},
        "children":[{"type":"tabs","look":{"corners":18,"background":{"dark":"#18213AA0","light":"#F0FAFFAA"},"blur-behind":16}},
        {"type":"panes","gap":16}]}}"##.replace("lake.svg",&key.source.path);
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let mut w = fixture::window();
        w.win_mut().window = (1280., 760.);
        w.set_screen_setup(crate::model::pane::ScreenSetup {
            colors: theme.look.default_colors(),
            ..Default::default()
        });
        let mut drawer = Drawer::new(theme, &mut w);
        select(&mut w, &layout);
        drawer.resolve(&w);
        drawer.dressing.load_pictures(&gpu);
        let scene = drawer.frame(&mut w, Pointed::default());
        let png = gpu.shot(&scene, &mut drawer.fonts, 1., None).finish().unwrap().0;
        assert!(!gpu.paint_failed());
        assert_eq!(scene.items.iter().filter(|item| matches!(item, crate::ui::scene::Item::Snapshot(_))).count(), 2);
        if let Some(dir) = std::env::var_os("YORI_SHOTS") {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}.png")), png).unwrap();
        }
    }
    remove(&key);
}

#[test]
fn root_and_hidden_blur_do_not_request_a_backdrop() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"row","look":{"blur-behind":4},"children":[{"type":"panes"},{"type":"empty","hidden":true,"look":{"blur-behind":4}}]}}"#,
    );
    let scene = drawer.frame(&mut w, Pointed::default());
    assert!(drawer.dressing.selected());
    assert!(!scene.snapshots());
}

#[test]
#[ignore = "requires a graphics adapter"]
fn a_delayed_picture_changes_neither_the_bar_nor_terminal_sizes_on_arrival() {
    use crate::model::workspace::Effect;
    use crate::ui::look_assets::tests::{picture, remove};
    let gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    drawer.frame(&mut w, Pointed::default());
    w.take_effects();
    let key = picture("delayed");
    select(&mut w,&r#"{"format":1,"root":{"type":"panes","look":{"sizes":{"pane.bar_height":86},"background":{"image":"sky.png"}}}}"#.replace("sky.png",&key.source.path));
    let before = drawer.frame(&mut w, Pointed::default());
    assert!(drawer.dressing.waiting());
    let bars = |scene: &Scene| {
        scene.hits.iter().filter_map(|h| matches!(h.target, Target::PaneBar(_)).then_some(h.rect.h)).collect::<Vec<_>>()
    };
    assert_eq!(bars(&before), [86., 86.]);
    assert_eq!(w.take_effects().iter().filter(|e| matches!(e, Effect::Resize { .. })).count(), 2);
    drawer.dressing.load_pictures(&gpu);
    remove(&key);
    let ready = drawer.frame(&mut w, Pointed::default());
    assert_eq!(bars(&ready), bars(&before));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Resize { .. })));
}

#[test]
fn decorative_floats_cover_cells_only_when_painted() {
    for (fill, hidden) in [(r##""#123456""##, true), (r#""none""#, false), (r#"{"image":"sky.png"}"#, true)] {
        for kind in [r#""type":"empty""#, r#""type":"column","children":[{"type":"empty"}]"#] {
            let mut w = fixture::window();
            let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
            let text=r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"}],"floats":[{KIND,"width":2000,"height":1500,"look":{"background":FILL}}]}}"#.replace("KIND",kind).replace("FILL",fill);
            select(&mut w, &text);
            drawer.frame(&mut w, Pointed::default());
            assert!(drawer.dressing.selected());
            assert_eq!(w.keyboard_pane().is_none(), hidden, "{text}");
        }
    }
}

#[test]
fn zero_bar_has_no_buttons() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    select(&mut w, r#"{"format":1,"root":{"type":"panes","look":{"sizes":{"pane.bar_height":0}}}}"#);
    let scene = drawer.frame(&mut w, Pointed::default());
    assert!(!scene.hits.iter().any(|h| matches!(h.target, Target::Close(_) | Target::Split(_))));
}

#[test]
fn program_background_stays_in_the_card_after_padding_collapses() {
    use crate::model::theme::Rgba;
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    w.win_mut().window = (1440., 900.);
    let p = w.keyboard_pane().unwrap();
    select(&mut w, r#"{"format":1,"root":{"type":"panes","look":{"sizes":{"pane.padding_x":400}}}}"#);
    let _ = drawer.frame(&mut w, Pointed::default());
    w.panes.get_mut(&p).unwrap().frame.colors.background = yori_vt::Rgb { r: 18, g: 52, b: 86 };
    let scene = drawer.build(&mut w, Pointed::default());
    let rect = w.pane_rects().into_iter().find(|(id, _)| *id == p).unwrap().1;
    let painted = scene
        .items
        .iter()
        .find_map(|i| match i {
            crate::ui::scene::Item::Rect { rect, fill, .. } if *fill == Rgba::rgb(18, 52, 86) => Some(*rect),
            _ => None,
        })
        .unwrap();
    assert!(painted.right() <= rect.right(), "{painted:?} {rect:?}");
}

#[test]
fn a_light_copy_keeps_its_picture_under_a_dark_screen_default() {
    use crate::model::{pane::ScreenSetup, theme::Theme};
    let mut w = fixture::window();
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    w.set_screen_setup(ScreenSetup { colors: Theme::dark().look.default_colors(), ..Default::default() });
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"panes","look":{"theme":"light","each-pane":{"background":{"image":"sky.png"}}}}}"#,
    );
    let scene = drawer.frame(&mut w, Pointed::default());
    assert!(drawer.dressing.waiting());
    assert!(!scene.items.iter().any(|i| matches!(i,crate::ui::scene::Item::Rect{rect,fill,..} if rect.w>200. && *fill==Theme::dark().look.background)));
}

#[test]
fn font_cells_follow_their_block_across_a_nearer_theme() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"root":{"type":"row","look":{"terminal-font":{"size":20,"line-height":1.5}},"children":[
        {"type":"panes","id":"left","look":{"theme":"light"}},
        {"type":"panes","id":"right","look":{"terminal-font":{"size":10,"cell-width":2}}}
    ]}}"#,
    );
    drawer.frame(&mut w, Pointed::default());
    let g = w.win().geometry.unwrap();
    let mut cells = Vec::new();
    for (node, n) in &drawer.dressing.shown.as_ref().unwrap().nodes {
        if n.block == Some(crate::model::blocks::Block::Panes) {
            let here = g.at_node(w.win(), node);
            cells.push((here.cell_w as u32, here.cell_h as u32));
        }
    }
    cells.sort();
    assert_eq!(cells, [(12, 15), (12, 30)]);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn scene_in_both_lights() {
    use crate::model::theme::Theme;
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let mut w = fixture::window();
        w.win_mut().window = (1440., 900.);
        w.set_screen_setup(crate::model::pane::ScreenSetup {
            colors: theme.look.default_colors(),
            ..Default::default()
        });
        let mut drawer = Drawer::new(theme, &mut w);
        w.switch_layout("scene").unwrap();
        drawer.resolve(&w);
        drawer.dressing.load_pictures(&gpu);
        let scene = drawer.frame(&mut w, Pointed::default());
        assert!(scene.snapshots());
        let png = gpu.shot(&scene, &mut drawer.fonts, 1., None).finish().unwrap().0;
        assert!(!gpu.paint_failed());
        let held = gpu.atlas_stats().0;
        let removed = drawer.fonts.retain_sets(&Default::default());
        gpu.remove_faces(&removed);
        assert!(gpu.atlas_stats().0 < held, "the Scene terminal glyphs must leave the atlas");
        if let Some(dir) = std::env::var_os("YORI_SHOTS") {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(format!("scene-{name}.png")), png).unwrap();
        }
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn readability_over_a_picture_is_remembered_after_reset() {
    use crate::ui::look_assets::tests::{picture, remove};
    let gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    for (color, warn) in [("black", false), ("white", true), ("white", false)] {
        let key = picture(color);
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
            <rect width="32" height="32" fill="{color}"/></svg>"#
        );
        std::fs::write(std::env::temp_dir().join(&key.source.path), svg).unwrap();
        let layout = r##"{"format":1,"root":{"type":"column","look":{
            "colors":{"look.foreground":"#FEFEFE"},"background":{"image":"sky.svg"},
            "each-pane":{"background":"none"}},"children":[{"type":"tabs"},{"type":"panes"}]}}"##
            .replace("sky.svg", &key.source.path);
        select(&mut w, &layout);
        drawer.resolve(&w);
        drawer.dressing.load_pictures(&gpu);
        remove(&key);
        drawer.frame(&mut w, Pointed::default());
        let warned = w.win().layout_notice.as_ref().is_some_and(|s| s.in_english().contains("hard to read"));
        assert_eq!(warned, warn, "{color}");
        w.reset_layout();
        drawer.frame(&mut w, Pointed::default());
    }
}

#[test]
fn contrast_is_checked_when_a_terminal_replaces_settings() {
    use crate::model::commands::Command;
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    w.run(Command::Settings, &[]).unwrap();
    let layout = r##"{"format":1,"root":{"type":"column","children":[{"type":"tabs"},{"type":"panes","look":{"colors":{"look.foreground":"#FFFFFF"},"each-pane":{"background":"#FFFFFF"}}}]}}"##;
    select(&mut w, layout);
    drawer.frame(&mut w, Pointed::default());
    let warned = |w: &crate::model::workspace::Workspace| {
        w.win().layout_notice.as_ref().is_some_and(|n| n.in_english().contains("hard to read"))
    };
    assert!(!warned(&w));
    w.run(Command::ClosePane, &[]).unwrap();
    drawer.frame(&mut w, Pointed::default());
    assert!(warned(&w));
}

#[test]
fn translucent_default_background_is_counted_once() {
    let mut w = fixture::window();
    // The file reader makes program colours opaque. Supply equal translucent
    // colours directly to isolate the painter's background decision.
    let mut theme = crate::model::theme::Theme::dark();
    theme.look.foreground = crate::model::theme::Rgba::rgb(255, 255, 255);
    theme.ui.pane = theme.look.foreground.with_alpha(0.5);
    theme.look.background = theme.ui.pane;
    let mut drawer = Drawer::new(theme, &mut w);
    let layout = r##"{"format":1,"root":{"type":"panes","look":{"background":"#000000"}}}"##;
    select(&mut w, layout);
    let scene = drawer.frame(&mut w, Pointed::default());
    assert!(!scene.reading.is_empty());
    assert!(!w.win().layout_notice.as_ref().is_some_and(|n| n.in_english().contains("hard to read")));
}

#[test]
fn hidden_bar_moves_by_padding_empty_and_gap_but_drag_edges_win() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    select(
        &mut w,
        r#"{"format":1,"window":{"title-bar":"hidden"},"root":{"type":"row","padding":24,
        "children":[{"type":"empty","size":100,"drag-edge":"right"},{"type":"empty","size":100,"gap":20},{"type":"panes","gap":20}]}}"#,
    );
    let frame = drawer.frame(&mut w, Pointed::default());
    for x in [15., 50., 135., 180., 255.] {
        assert_eq!(frame.hit(x, 100.).map(|h| &h.target), Some(&Target::MoveWindow), "{x}");
    }
    assert!(matches!(frame.hit(125., 100.).map(|h| &h.target), Some(Target::Edge { .. })));

    select(
        &mut w,
        r#"{"format":1,"window":{"title-bar":"hidden"},"root":{"type":"column","children":[
        {"type":"tabs"},{"type":"row","children":[
            {"type":"column","id":"list","size":280,"head":["logo"],"card":true,"children":[{"type":"machines"}]},
            {"type":"panes"}]}]}}"#,
    );
    let frame = drawer.frame(&mut w, Pointed::default());
    let plus = frame.new_tab.unwrap();
    let head = frame.places.spot("list").unwrap().slot;
    let target = |x, y| frame.hit(x, y).map(|h| &h.target);
    assert!(head.y > 0.);
    assert_eq!(target(head.right() - 40., head.y + 15.), Some(&Target::MoveWindow));
    assert_eq!(target(plus.right() + 4., plus.y + 8.), Some(&Target::MoveWindow));
    assert_eq!(target(plus.x + 4., plus.y + 8.), Some(&Target::NewTab));
    assert_ne!(target(head.right() - 40., head.bottom() - 50.), Some(&Target::MoveWindow));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn window_shot_keeps_clear_and_half_white_pixels() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    select(
        &mut w,
        r##"{"format":1,"window":{"behind":"see-through"},"root":{"type":"row","padding":40,
        "children":[{"type":"empty","look":{"background":"#FFFFFF80"}}]}}"##,
    );
    w.win_mut().layout_notice = None;
    let scene = drawer.frame(&mut w, Pointed::default());
    assert_eq!(scene.clear.a, 0);
    let png = gpu.shot(&scene, &mut drawer.fonts, 1., None).finish().unwrap().0;
    let pixels = image::load_from_memory(&png).unwrap().into_rgba8();
    assert_eq!(pixels[(1, 1)].0, [0; 4]);
    assert_eq!(pixels[(80, 80)].0, [255, 255, 255, 128]);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn frost_replaces_half_transparent_pixels_through_rounded_edges() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    w.win_mut().window = (400., 300.);
    select(
        &mut w,
        r##"{"format":1,"window":{"behind":"see-through"},
        "root":{"type":"row","padding":40,"look":{"background":"#FF00FF80"},
        "children":[{"type":"empty","look":{"corners":32,"blur-behind":20}}]}}"##,
    );
    w.win_mut().layout_notice = None;
    let scene = drawer.frame(&mut w, Pointed::default());
    assert!(scene.snapshots());
    let png = gpu.shot(&scene, &mut drawer.fonts, 1., None).finish().unwrap().0;
    let pixels = image::load_from_memory(&png).unwrap().into_rgba8();
    assert_eq!(pixels[(1, 1)].0, [255, 0, 255, 128]);
    assert_eq!(pixels[(150, 150)], pixels[(1, 1)]);
    for pixel in pixels.pixels() {
        assert!(pixel[3].abs_diff(128) <= 1, "{pixel:?}");
        assert_eq!(&pixel.0[..3], &[255, 0, 255]);
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn window_only_access_cards_hide_translucent_panes() {
    use crate::model::theme::{Rgba, Theme};
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    for behind in ["see-through", "blur"] {
        let (mut w, _) = super::super::asked::asked(r#"{"type":"panes"}"#);
        let mut theme = Theme::dark();
        theme.ui.dialog.a = 32;
        theme.ui.pane.a = 32;
        let mut drawer = Drawer::new(theme, &mut w);
        select(&mut w, &format!(r#"{{"format":1,"window":{{"behind":"{behind}"}},"root":{{"type":"panes"}}}}"#));
        let mut scene = drawer.frame(&mut w, Pointed::default());
        assert!(drawer.dressing.shown.is_none());
        assert!(scene.transparent());
        let card = scene.hits.iter().find(|h| h.target == Target::DriverCard).unwrap().rect;
        let offset =
            scene.items.iter().position(|i| matches!(i,crate::ui::scene::Item::Rect{rect,..} if *rect==card)).unwrap();
        scene.items = scene.items[offset..].to_vec().into();
        let mut over = |color| {
            let mut background = Scene::default();
            background.rect(card, color, 0.);
            let mut frame = scene.clone();
            frame.items.insert(0, background.items[0].clone());
            let inside = Rect::new(card.x + 15., card.y + 15., card.w - 30., card.h - 30.);
            gpu.shot(&frame, &mut drawer.fonts, 1., Some(inside)).finish().unwrap().0
        };
        assert!(over(Rgba::rgb(255, 0, 0)) == over(Rgba::rgb(0, 255, 255)));
    }
}

#[test]
#[ignore = "requires two graphics devices"]
fn migration_rebuilds_pictures_and_marks_beside_idle_browser_and_viewer_frames() {
    use crate::model::{icon, theme::Rgba};
    use crate::ui::{
        gpu::Gpu,
        look_assets::tests::{picture, remove},
        scene::Item,
        text::Face,
    };
    let mut old = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    let key = picture("migration");
    let layout = include_str!("../../../../model/layouts/tests/every-look.json").replace("sky.png", &key.source.path);
    select(&mut w, &layout);
    drawer.resolve(&w);
    let browser = 10;
    let viewer = 11;
    old.upload_surface(browser, 2, 2, &[0, 40, 210, 255].repeat(4));
    old.upload_surface(viewer, 3, 2, &[210, 40, 0, 255].repeat(6));
    let mut review = Scene { size: (300., 60.), ..Default::default() };
    review.items.push(Item::Text {
        x: 8.,
        baseline: 36.,
        face: Face::Ui,
        size: 20.,
        spacing: 0.,
        colour: Rgba::rgb(255, 255, 255),
        text: crate::language::Theirs::id("Review 😀").into(),
    });
    let mark = icon::Icon::parse("yori.svg", icon::bundled("yori.svg").unwrap()).unwrap();
    review.items.push(Item::Svg { rect: Rect::new(240., 8., 40., 40.), svg: mark, dulled: false, alpha: 1. });
    let mut draw = |gpu: &mut Gpu, drawer: &mut Drawer| {
        drawer.dressing.load_pictures(gpu);
        let mut scene = drawer.frame(&mut w, Pointed::default());
        assert!(scene.items.iter().any(
            |item| matches!(item,Item::Paint(p) if p.texture.as_ref().and_then(std::sync::Weak::upgrade).is_some())
        ));
        for (id, x) in [(browser, 10.), (viewer, 60.)] {
            scene.items.push(Item::Surface { id, rect: Rect::new(x, 10., 40., 40.), radius: 0. });
        }
        let main = gpu.shot(&scene, &mut drawer.fonts, 1., None).finish().unwrap().0;
        let pixels = image::load_from_memory(&main).unwrap().into_rgba8();
        assert_eq!(pixels[(30, 30)].0, [210, 40, 0, 255]);
        assert_eq!(pixels[(80, 30)].0, [0, 40, 210, 255]);
        let second = gpu.shot(&review, &mut drawer.fonts, 1., None).finish().unwrap().0;
        assert!(gpu.atlas_stats().0 > 0);
        assert!(!gpu.paint_failed());
        (main, second)
    };
    let before = draw(&mut old, &mut drawer);
    let mut new = Gpu::new(wgpu::Instance::default(), None).unwrap();
    new.remade(&old).unwrap();
    drop(old);
    drawer.dressing.reload_pictures();
    let after = draw(&mut new, &mut drawer);
    remove(&key);
    assert!(before.0 == after.0, "layout or idle surfaces changed");
    assert!(before.1 == after.1, "review text or marks changed");
}
