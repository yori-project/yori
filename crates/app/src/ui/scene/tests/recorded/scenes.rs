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
fn written(scene: &Scene) -> String {
    let mut out = String::new();
    for item in &scene.items {
        writeln!(out, "{item:?}").unwrap();
    }
    for hit in &scene.hits {
        writeln!(out, "{:?} {} {:?}", hit.rect, named(&hit.target), hit.label.text()).unwrap();
    }
    out
}

#[test]
#[ignore = "compares with the T5x.3 baseline in YORI_RECORDED"]
fn every_window_is_drawn_as_it_was_recorded() {
    let mut differences = Vec::new();
    for case in cases::all() {
        let mut w = case.window();
        let mut drawer = Drawer::new(case.theme.clone(), &mut w);
        let mut text = written(&drawer.frame(&mut w, Pointed::default()));
        // A panel with no room closes as it is measured, saying why: the
        // frame that closes it, then the one after, where it differs.
        let next = written(&drawer.frame(&mut w, Pointed::default()));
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
            differences.extend(kept::same_as_recorded(&name, &written(&scene)).err());
        }
    }
    kept::none_differ(differences);
}

#[test]
fn layout_reset_restores_the_entire_recorded_frame() {
    use crate::model::layouts::{Found, read};
    let mut w = fixture::window();
    let mut drawer = Drawer::new(crate::model::theme::Theme::dark(), &mut w);
    let before = written(&drawer.frame(&mut w, Pointed::default()));
    let mut found = Found { names: vec!["hills".into()], files: Vec::new() };
    w.layouts_read(found.clone());
    w.switch_layout("hills").unwrap();
    found.use_only(w.layouts_in_use());
    let text =
        r##"{"format":1,"root":{"type":"panes","look":{"background":"#123456","colors":{"ui.pane":"#aabbcc"}}}}"##;
    let entry = found.files.iter_mut().find(|f| f.name == "hills").unwrap();
    entry.text = Some(text.into());
    entry.says = read(text).map(std::sync::Arc::new);
    w.layouts_read(found);
    assert_ne!(written(&drawer.frame(&mut w, Pointed::default())), before);
    w.reset_layout();
    assert_eq!(written(&drawer.frame(&mut w, Pointed::default())), before);
}
