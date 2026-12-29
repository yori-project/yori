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

fn select(w: &mut crate::model::workspace::Workspace, text: &str) {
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
    let key = picture("recorded");
    let layout = serde_json::json!({"format":1,"root":{"type":"panes","look":{
        "theme":"light","background":{"image":key.path}
    }}});
    select(&mut w, &layout.to_string());
    drawer.resolve(&w);
    drawer.dressing.load_pictures(&gpu);
    remove(&key);
    let dressed = drawer.frame(&mut w, Pointed::default());
    assert_ne!(plain.clear, dressed.clear);
    assert!(dressed.items.iter().any(|item| matches!(item,Item::Paint(p) if p.texture.is_some())));
    assert_ne!(pixels, gpu.shot(&dressed, &mut drawer.fonts, 1., None).finish().unwrap().0);
    assert!(!gpu.paint_failed());
    w.reset_layout();
    let reset = drawer.frame(&mut w, Pointed::default());
    assert_eq!(written(&plain), written(&reset));
    assert_eq!(pixels, gpu.shot(&reset, &mut drawer.fonts, 1., None).finish().unwrap().0);
}
