mod appearance;
mod dividers;

use super::*;
use crate::model::blocks::{LookNumbers, Side};
use crate::model::layouts::{self, editor::prepare};
use crate::model::workspace::tests::{T, connected};
use crate::ui::scene::{Item, Scene, tests::with_look};

pub(super) fn editor(root: &str) -> T {
    let mut w = connected(None, vec![]);
    let text = format!(r#"{{"format":1,"root":{root}}}"#);
    let layout = layouts::read(&text).unwrap();
    let view = w.win_mut();
    view.layout.name = "desk".into();
    view.tree = Some(layout.tree(&LookNumbers::default()).into());
    view.layout.shown = Some(layout.into());
    w.layouts.copies.editor.live = true;
    w.layouts.copies.editor.menu = Some((Menu::Tree, Rect::default()));
    w
}

pub(super) fn render(w: &Workspace, width: f32, size: f32) -> Scene {
    with_look(None, |look, fonts| {
        let look = crate::ui::scene::Look { ui_size: size, ..look.clone() };
        let mut scene = Scene { size: (width, 900.), places: w.places().into(), ..Scene::default() };
        let area = Rect::new(20., 10., width, 2400.);
        scene.items.push(Item::Clip(Some(area)));
        let mut canvas = Canvas { s: &mut scene, look: &look, fonts };
        if width < 400. {
            draw(&mut canvas, w, area);
        } else {
            overlay::paint(&mut canvas, w);
        }
        scene
    })
}

fn button<'a>(s: &'a Scene, label: &str) -> &'a crate::ui::scene::Hit {
    s.hits.iter().find(|h| h.label.text() == label).unwrap_or_else(|| panic!("no {label}"))
}

#[test]
fn default_order_restores_absent_fields_for_every_piece_list() {
    for kind in ["tabs", "account", "machines", "agents", "files", "panes", "terminal", "column"] {
        let fields = match kind {
            "panes" | "terminal" => r#""bar":[],"drop-order":[]"#,
            "column" => r#""children":[{"type":"panes"}],"head":["logo"]"#,
            _ => r#""pieces":[]"#,
        };
        let mut w = editor(&format!(r#"{{"type":"{kind}",{fields}}}"#));
        let node = tree(&w);
        let property = pieces::apply(node, pieces::Change::Defaults).unwrap();
        let edit = w.change_layout_field(node, property);
        w.edit_layout(edit);
        let request = w.layouts.copies.take_asked().pop().unwrap();
        let after = prepare(&request).unwrap().layout;
        let json: serde_json::Value = serde_json::from_str(&after.text).unwrap();
        for key in ["pieces", "bar", "drop-order", "head"] {
            assert!(json["root"].get(key).is_none(), "{kind} retained {key}");
        }
        let node = after.tree(&LookNumbers::default());
        assert!(after.default_pieces(&node));
        assert!(node.draws.pieces.is_none() && node.draws.drop_order.is_none() && node.draws.head.is_empty());
    }
}

#[test]
fn a_switch_can_take_the_whole_row_without_inverting_its_label() {
    let row = Rect::new(0., 0., 1., 30.);
    assert_eq!(controls::switch_label(row).w, 0.);
}

#[test]
fn an_explicit_empty_head_can_be_reset_but_hiding_it_again_is_a_no_op() {
    let mut w = editor(r#"{"type":"column","children":[{"type":"panes"}],"head":[]}"#);
    let node = tree(&w);
    assert!(!w.layout_choice_selected(node, &Property::DefaultPieces));
    let edit = w.change_layout_field(node, Property::Pieces(vec![]));
    w.edit_layout(edit);
    assert!(w.layouts.copies.take_asked().is_empty());
}

#[test]
fn only_movable_blocks_show_a_grab_cursor() {
    let mut w = editor(r#"{"type":"row","children":[{"type":"panes"}]}"#);
    let s = render(&w, 700., 13.);
    assert!(button(&s, "Block: panes").target.draggable());
    assert!(!button(&s, "Block: row").target.draggable());
    assert!(!button(&s, "Preview: row").target.draggable());
    w.switch_layout("agents").unwrap();
    assert!(!button(&render(&w, 700., 13.), "Preview: agents").target.draggable());
}

#[test]
fn narrow_dropdown_stays_inside_the_column() {
    let w = editor(r#"{"type":"tabs"}"#);
    let s = render(&w, 120., 13.);
    let rect = s.dropdown_buttons[0].1;
    assert!(rect.x >= 20. && rect.right() <= 140.);
}

#[test]
fn floats_are_painted_after_all_nonfloating_siblings() {
    let w = editor(
        r#"{"type":"row","children":[{"type":"panes","floats":[{"type":"files","width":200,"height":180}]},{"type":"agents"}]}"#,
    );
    let s = render(&w, 700., 13.);
    let index = |name| s.hits.iter().position(|h| h.label.text() == name).unwrap();
    assert!(index("Preview: files") > index("Preview: agents"));
}

#[test]
fn dropping_on_a_hidden_chip_marks_its_edge() {
    let mut w = editor(r#"{"type":"row","children":[{"type":"panes"},{"type":"files","hidden":true}]}"#);
    let before = render(&w, 700., 13.);
    w.layouts.copies.editor.drop = Some(("files".into(), Side::Right));
    let after = render(&w, 700., 13.);
    let chip = button(&after, "Block: files").rect;
    assert!(after.items.iter().any(
        |item| matches!(item,Item::Rect{rect,..} if rect.right()==chip.right() && rect.h==chip.h && rect.w<chip.w)
            && !before.items.contains(item)
    ));
}

#[test]
fn a_row_offers_card() {
    let w = editor(r#"{"type":"row","children":[{"type":"panes"}]}"#);
    button(&render(&w, 700., 13.), "Card: off");
}

#[test]
fn a_content_sized_only_child_has_size_choices_but_no_drag_edge() {
    let mut w = editor(r#"{"type":"column","children":[{"type":"files","size":{"content":0.5}}]}"#);
    w.layouts.copies.editor.selected = Some("files".into());
    let s = render(&w, 700., 13.);
    button(&s, "Rest");
    button(&s, "Fixed");
    assert!(!s.hits.iter().any(|h| h.label.text() == "None"));
    assert!(s.items.iter().any(|i| matches!(i,Item::Text{text,..} if text.text()=="Content")));
}

#[test]
fn repeated_spacers_remain_available() {
    let w = editor(r#"{"type":"tabs","pieces":["spacer","spacer"]}"#);
    assert!(pieces::available(tree(&w)).contains(&crate::model::blocks::LayoutPiece::Spacer));
}

#[test]
fn both_arrows_fit_on_a_single_row_at_large_text_sizes() {
    let w = editor(r#"{"type":"tabs","pieces":["tabs","jump","mic"]}"#);
    let mut w = w;
    w.layouts.copies.editor.pieces = true;
    let s = render(&w, 1280., 34.);
    assert_eq!(button(&s, "Move jump earlier").rect.y, button(&s, "Move jump later").rect.y);
}

#[test]
fn browsing_preserves_native_window_edges_until_editing_starts() {
    use crate::model::layouts::window::{Bar, WindowKind};
    use crate::model::{commands::Command, keymap::Platform, workspace::Section};
    use crate::ui::scene::{Drawing, Look, build_at_scale};
    let mut w = connected(None, vec![]);
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(Section::Layouts);
    w.switch_layout("agents").unwrap();
    with_look(None, |look, fonts| {
        let look = Look { platform: Platform::Other, ..look.clone() };
        let kind = WindowKind { bar: Bar::Hidden, ..WindowKind::default() };
        for live in [false, true] {
            w.layouts.copies.editor.live = live;
            let scene = build_at_scale(&w, &look, fonts, 1., Drawing { kind, resize: true });
            assert!(scene.layout_overlay.is_some());
            assert_eq!(matches!(scene.hit(1., 1.).unwrap().target, Target::ResizeWindow(_)), !live);
        }
    });
}
