use super::*;
use crate::model::theme::{Rgba, Theme};
use crate::ui::scene::Look;

fn layout(root: &str, id: &str) -> T {
    let mut w = editor(root);
    w.layouts.copies.editor.menu = None;
    w.layouts.copies.editor.selected = Some(id.into());
    w
}

fn paint(w: &Workspace, size: (f32, f32), hover: Option<Target>) -> Scene {
    with_look(None, |look, fonts| {
        let theme = Theme::light();
        let look = Look { theme: &theme, hover, ..look.clone() };
        let mut s = Scene { size, places: w.places().into(), ..Scene::default() };
        overlay::paint(&mut Canvas { s: &mut s, look: &look, fonts }, w);
        s
    })
}

fn fill(s: &Scene, area: Rect) -> Rgba {
    s.items
        .iter()
        .find_map(|i| match i {
            Item::Rect { rect, fill, .. } if *rect == area => Some(*fill),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing fill at {area:?}"))
}

#[test]
fn the_body_stops_above_an_opaque_footer() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    w.layouts.copies.editor.pieces = true;
    w.layouts.copies.editor.scroll = 75.;
    let s = paint(&w, (700., 760.), None);
    let view = s.layout_overlay.unwrap().body.view;
    let remove = button(&s, "Remove block").rect;
    assert!(view.bottom() + 6. <= remove.y);
    let last = s.items.iter().rposition(|i| matches!(i, Item::Clip(Some(r)) if *r == view)).unwrap();
    assert!(s.items[last..].iter().any(|i| matches!(i,
        Item::Rect { rect, fill, .. } if rect.y == remove.y && rect.w >= view.w
            && rect.h >= remove.h && fill.a == 255)));
}

#[test]
fn short_inspectors_keep_the_tabs_clear_of_remove() {
    let w = layout(r#"{"type":"panes"}"#, "panes");
    let s = paint(&w, (1200., 310.), None);
    let dock = s.layout_overlay.unwrap().dock;
    assert!(dock.h < 220.);
    let remove = button(&s, "Remove block").rect;
    assert!(button(&s, "Pieces").rect.bottom() <= remove.y);
    assert!(remove.bottom() <= dock.bottom());
}

#[test]
fn collapsed_inspector_stays_below_the_toolbar_in_a_short_window() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    w.layouts.copies.editor.aiming = true;
    let s = paint(&w, (690., 182.), None);
    let overlay = s.layout_overlay.unwrap();
    assert!(overlay.dock.y >= overlay.between.y);
    assert!(overlay.dock.bottom() <= s.size.1);
}

#[test]
fn the_first_inner_edge_wins_unless_configured() {
    for (field, side) in [("", Side::Left), (r#","drag-edge":"right""#, Side::Right)] {
        let w = layout(
            &format!(
                r#"{{"type":"row","children":[{{"type":"machines","size":200}},{{"type":"panes"{field}}},{{"type":"agents","size":180}}]}}"#
            ),
            "panes",
        );
        let s = render(&w, 1280., 13.);
        assert_eq!(button(&s, "Resize panes").target, target(&w, Press::Resize("panes".into(), side)));
        assert_eq!(button(&s, "Add beside panes").target, target(&w, Press::Menu(Menu::Add(side))));
    }
}

#[test]
fn closed_blocks_do_not_put_a_handle_on_the_outer_edge() {
    let w = layout(
        r#"{"type":"row","children":[{"type":"machines","size":200},{"type":"panes"},{"type":"chat"}]}"#,
        "panes",
    );
    let s = render(&w, 1280., 13.);
    assert_eq!(button(&s, "Resize panes").target, target(&w, Press::Resize("panes".into(), Side::Left)));
}

#[test]
fn short_edges_never_stack_two_controls() {
    let w = layout(
        r#"{"type":"column","children":[{"type":"row","size":44,"children":[{"type":"empty","id":"one","size":200},{"type":"empty","id":"two"}]},{"type":"files"}]}"#,
        "one",
    );
    let s = render(&w, 1280., 13.);
    let resize = button(&s, "Resize one").rect;
    if let Some(add) = s.hits.iter().find(|h| h.label.text() == "Add beside one") {
        assert_eq!(add.rect.shared(resize).h, 0.);
    }
}

#[test]
fn a_resize_at_the_corner_keeps_the_badge_and_handle_inside() {
    let mut w = layout(
        r#"{"type":"column","children":[{"type":"row","size":44,"children":[{"type":"machines","size":200},{"type":"panes"}]},{"type":"files"}]}"#,
        "machines",
    );
    w.layouts.copies.editor.resize =
        Some(crate::model::layouts::editor::ResizePreview { side: Side::Right, delta: -199., pixels: 1. });
    let s = render(&w, 1280., 13.);
    let handle = button(&s, "Resize machines").rect;
    let badge = s
        .items
        .iter()
        .find_map(|i| match i {
            Item::Rect { rect, .. } if rect.w == 86. && rect.h == 30. => Some(*rect),
            _ => None,
        })
        .unwrap();
    assert!(badge.x >= 0. && badge.y >= 0., "{badge:?}");
    assert!(handle.x >= 4. && handle.y >= 4., "{handle:?}");
}

#[test]
fn a_drop_on_a_thin_top_row_keeps_its_label_inside() {
    let mut w = layout(r#"{"type":"column","children":[{"type":"empty","size":8},{"type":"panes"}]}"#, "panes");
    w.layouts.copies.editor.drop = Some(("empty".into(), Side::Top));
    let s = render(&w, 1280., 13.);
    let pill = s
        .items
        .iter()
        .find_map(|i| match i {
            Item::Rect { rect, radius: 14., .. } if rect.h == 34. => Some(*rect),
            _ => None,
        })
        .unwrap();
    assert!(pill.y >= 0. && pill.bottom() <= s.size.1);
}

#[test]
fn the_divider_follows_the_content_cap() {
    let w = layout(r#"{"type":"column","children":[{"type":"files","size":210}]}"#, "files");
    let s = render(&w, 1280., 13.);
    let top = button(&s, "Fixed").rect.y;
    let bottom = button(&s, "Content").rect.bottom();
    let divider = s
        .items
        .iter()
        .find_map(|i| match i {
            Item::Rect { rect, .. }
                if rect.h == 1. && rect.y > top && rect.w == s.layout_overlay.unwrap().body.view.w =>
            {
                Some(rect.y)
            }
            _ => None,
        })
        .unwrap();
    assert!(divider > bottom && divider < bottom + 24.);
}

#[test]
fn a_narrow_size_field_wraps_instead_of_losing_both_choices() {
    let w = layout(r#"{"type":"row","children":[{"type":"files","size":210}]}"#, "files");
    with_look(None, |look, fonts| {
        let look = Look { ui_size: 28., ..look.clone() };
        let mut s = Scene { size: (700., 900.), ..Scene::default() };
        let dock = Rect::new(14., 150., 246., 550.);
        inspector::draw(&mut Canvas { s: &mut s, look: &look, fonts }, &w, dock, selected(&w));
        for name in ["Rest", "Fixed"] {
            let r = button(&s, name).rect;
            assert!(r.w >= 48. && r.bottom() < button(&s, "Decrease size").rect.y);
        }
    });
}

#[test]
fn all_pills_are_readable_and_overflow_counts_the_rest() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    w.layouts.copies.editor.pieces = true;
    let s = render(&w, 1280., 13.);
    let first = button(&s, "icon").rect;
    let pills = s.hits.iter().filter(|h| h.rect.y == first.y).collect::<Vec<_>>();
    assert!(pills.iter().all(|h| h.rect.w >= 40.));
    let count =
        crate::model::blocks::pieces::available(Block::Panes).unwrap().len() - crate::model::blocks::pieces::HEAD.len();
    let overflow = format!("+{}", count - pills.len());
    assert!(s.items.iter().any(|i| matches!(i,Item::Text{text,..} if text.text()==overflow)));
    assert!(button(&s, "title").rect.w >= 40.);
}

#[test]
fn a_hovered_piece_uses_the_accent_pair_in_light_mode() {
    let mut w = layout(r#"{"type":"panes","bar":["icon"]}"#, "panes");
    w.layouts.copies.editor.pieces = true;
    let hover = target(&w, Press::Reorder("panes".into(), 0));
    let s = paint(&w, (1280., 900.), Some(hover));
    let pill = button(&s, "icon").rect.inset(1., 1., 1., 1.);
    assert_eq!(fill(&s, pill), Theme::light().ui.accent);
}

#[test]
fn light_cards_cast_a_dark_shadow() {
    let w = layout(r#"{"type":"panes"}"#, "panes");
    let s = paint(&w, (1280., 900.), None);
    let dock = s.layout_overlay.unwrap().dock;
    assert_eq!(fill(&s, Rect { y: dock.y + 5., ..dock }), Rgba::rgb(0, 0, 0).with_alpha(0.16));
}

#[test]
fn removal_counts_nested_blocks() {
    for (children, hint) in [
        (r#"{"type":"files"}"#, "Also removes 1 nested block"),
        (r#"{"type":"files"},{"type":"agents"}"#, "Also removes 2 nested blocks"),
    ] {
        let w = layout(&format!(r#"{{"type":"column","children":[{children}]}}"#), "column");
        button(&render(&w, 1280., 13.), hint);
    }
}

#[test]
fn exhausted_piece_lists_have_no_add_button() {
    let mut w = layout(r#"{"type":"machines"}"#, "machines");
    w.layouts.copies.editor.pieces = true;
    assert!(pieces::available(tree(&w)).is_empty());
    assert!(!render(&w, 1280., 13.).hits.iter().any(|h| h.label.text() == "Add piece"));
}

#[test]
fn a_full_heading_offers_its_repeatable_spacer_directly() {
    use crate::model::blocks::LayoutPiece::Spacer;
    let mut w = layout(
        r#"{"type":"column","head":["logo","spacer","collapse","window-buttons"],"children":[{"type":"panes"}]}"#,
        "column",
    );
    w.layouts.copies.editor.pieces = true;
    let s = render(&w, 1280., 13.);
    assert!(!s.hits.iter().any(|h| h.label.text() == "Add piece"));
    let add = Press::Piece("column".into(), pieces::Change::Include(Spacer));
    assert_eq!(button(&s, "Add spacer").target, target(&w, add));
}

#[test]
fn no_save_action_without_window_changes() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    w.layouts.copies.editor.open_menu(Menu::More, Rect::default());
    assert!(!render(&w, 1280., 13.).hits.iter().any(|h| h.label.text() == "Save to layout"));
}

#[test]
fn a_preview_is_never_a_drop_target() {
    let w = layout(r#"{"type":"panes"}"#, "panes");
    let s = render(&w, 1280., 13.);
    assert_eq!(gestures::block(&button(&s, "Preview: panes").target), None);
}

#[test]
fn hovering_the_scrim_does_not_light_up_menu_notes() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    w.layouts.copies.editor.open_menu(Menu::More, Rect::default());
    let plain = paint(&w, (1280., 900.), None);
    let hovered = paint(&w, plain.size, Some(target(&w, Press::Dismiss)));
    assert_eq!(plain.items.len(), hovered.items.len());
}

#[test]
fn layout_actions_has_hover_feedback() {
    let w = layout(r#"{"type":"panes"}"#, "panes");
    let plain = paint(&w, (1280., 900.), None);
    let more = button(&plain, "Layout actions");
    let hovered = paint(&w, plain.size, Some(more.target.clone()));
    assert_ne!(fill(&plain, more.rect), fill(&hovered, more.rect));
}

#[test]
fn a_lone_visible_panes_has_no_resize_and_inserts_toward_the_sidebar() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    let layout = layouts::read(layouts::YORIS_FILE).unwrap();
    w.win_mut().tree = Some(layout.tree(&LookNumbers::default()).into());
    w.win_mut().layout.shown = Some(layout.into());
    let s = render(&w, 1280., 13.);
    assert!(!s.hits.iter().any(|h| h.label.text() == "Resize panes"));
    let plus = button(&s, "Add beside panes");
    assert_eq!(plus.target, target(&w, Press::Menu(Menu::Add(Side::Left))));
    assert_eq!(plus.rect.x + plus.rect.w / 2., s.places.spot("panes").unwrap().slot.x);
}

#[test]
fn the_last_block_in_a_column_has_a_top_handle() {
    let w = layout(r#"{"type":"column","children":[{"type":"tabs"},{"type":"panes"}]}"#, "panes");
    let s = render(&w, 1280., 13.);
    assert_eq!(button(&s, "Resize panes").target, target(&w, Press::Resize("panes".into(), Side::Top)));
    assert_eq!(button(&s, "Add beside panes").target, target(&w, Press::Menu(Menu::Add(Side::Top))));
}

#[test]
fn spacers_take_the_remaining_space_in_the_sample() {
    let mut w = layout(r#"{"type":"tabs","pieces":["tabs","spacer","jump"]}"#, "tabs");
    w.layouts.copies.editor.pieces = true;
    let s = render(&w, 1280., 13.);
    let first = button(&s, "tabs").rect;
    let spacer = button(&s, "spacer").rect;
    let last = button(&s, "jump").rect;
    assert!(spacer.w > first.w && spacer.w > last.w);
    assert_eq!(spacer.x, first.right());
    assert_eq!(spacer.right(), last.x);
}

#[test]
fn the_add_button_is_inset_on_the_outer_window_edge() {
    let w = layout(r#"{"type":"panes"}"#, "panes");
    let s = render(&w, 640., 13.);
    let plus = button(&s, "Add beside panes").rect;
    assert!(plus.x >= 4. && plus.right() <= s.size.0 - 4.);
}

#[test]
fn browsing_agents_only_draws_a_picker_and_actions() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    w.switch_layout("agents").unwrap();
    w.layouts.copies.editor.live = false;
    let s = paint(&w, (1280., 900.), None);
    for label in ["Layout: Agents", "Duplicate to edit", "Done"] {
        let r = button(&s, label).rect;
        assert!(s.layout_overlay.unwrap().bar.contains(r.x, r.y));
    }
    let bar = s.layout_overlay.unwrap().bar;
    assert_eq!(s.hit(bar.x + 10., bar.y + 10.).unwrap().target, target(&w, Press::Dismiss));
    assert!(s.hit(100., 500.).is_none());
    assert!(!s.hits.iter().any(|h| matches!(h.label.text(), "Move inspector" | "All blocks" | "Layout actions")));
    assert!(!s.items.iter().any(|i| matches!(i,Item::Rect{rect,..} if rect.w==1280. && rect.h==900.)));
    w.layouts.copies.editor.live = true;
    button(&paint(&w, (1280., 900.), None), "Move inspector");
}

#[test]
fn fixed_uses_the_shared_width_without_padding_or_gap() {
    let w = layout(
        r#"{"type":"row","padding":12,"children":[{"type":"empty","size":240},{"type":"panes","gap":10}]}"#,
        "panes",
    );
    let s = render(&w, 1280., 13.);
    let px = w.win().window.0 - 24. - 240. - 10.;
    assert_eq!(button(&s, "Fixed").target, target(&w, Press::Change("panes".into(), Property::Fixed(px))));
}

#[test]
fn middle_handles_are_clear_of_add_on_both_axes() {
    for axis in ["row", "column"] {
        let w = layout(
            &format!(
                r#"{{"type":"{axis}","children":[{{"type":"empty","size":180}},{{"type":"panes"}},{{"type":"empty","size":180}}]}}"#
            ),
            "panes",
        );
        let s = render(&w, 1280., 13.);
        let edges: Vec<_> = s.hits.iter().filter(|h| h.label.text() == "Resize panes").collect();
        assert_eq!(edges.len(), 2, "{axis}");
        for h in edges {
            let overlap = button(&s, "Add beside panes").rect.shared(h.rect);
            assert!(overlap.w * overlap.h == 0.);
        }
    }
}

#[test]
fn inspector_avoids_the_selected_sidebar_unless_moved_by_hand() {
    let mut w = layout(r#"{"type":"row","children":[{"type":"panes"},{"type":"machines","size":250}]}"#, "machines");
    let size = w.win().window;
    let s = paint(&w, size, None);
    let dock = s.layout_overlay.unwrap().dock;
    assert!(dock.right() < button(&s, "Resize machines").rect.x);
    w.layouts.copies.editor.dock = Some((size.0 - 390., 190.));
    assert_eq!(paint(&w, size, None).layout_overlay.unwrap().dock.x, size.0 - 390.);
}

#[test]
fn inspector_ancestors_are_direct_selection_targets() {
    let w = layout(
        r#"{"type":"row","id":"window","children":[{"type":"column","id":"sidebar","children":[{"type":"machines"}]}]}"#,
        "machines",
    );
    let s = render(&w, 1280., 13.);
    for id in ["window", "sidebar"] {
        assert_eq!(button(&s, id).target, target(&w, Press::Preview(id.into())));
    }
}

#[test]
fn piece_drop_zone_spans_the_switch_and_arrows() {
    let mut w = layout(r#"{"type":"panes","bar":["icon","title","state"]}"#, "panes");
    w.layouts.copies.editor.pieces = true;
    let s = render(&w, 1280., 13.);
    let arrow = button(&s, "Move title later").rect;
    let row = target(&w, Press::Reorder("panes".into(), 1));
    assert!(s.hits.iter().any(|h| h.target == row && h.rect.contains(arrow.x + 1., arrow.y + 1.)));
    assert_ne!(s.hit(arrow.x + 1., arrow.y + 1.).unwrap().target, row);
}

#[test]
fn reordering_marks_the_correct_edge_and_the_matching_sample_until_cancelled() {
    let mut w = layout(r#"{"type":"panes","bar":["icon","title","state"]}"#, "panes");
    w.layouts.copies.editor.pieces = true;
    let accent = Theme::light().ui.accent;
    for from in [0, 2] {
        w.layouts.copies.editor.reorder_from = Some(from);
        w.layouts.copies.editor.reorder_to = Some(1);
        let s = paint(&w, (1280., 900.), None);
        let sample = button(&s, "title").rect.inset(1., 1., 1., 1.);
        assert_eq!(fill(&s, sample), accent);
        let zone = s.hits.iter().find(|h| h.label.text() == "title" && h.rect.w > sample.w + 2.).unwrap().rect;
        let y = if from == 0 { zone.bottom() + 1. } else { zone.y - 3. };
        let line = Rect { y, h: 2., ..zone };
        assert_eq!(fill(&s, line), accent);
        w.layouts.copies.editor.cancel_drag();
        let s = paint(&w, (1280., 900.), None);
        assert_ne!(fill(&s, sample), accent);
        assert!(!s.items.iter().any(|i| matches!(i,Item::Rect{rect,..} if *rect == line)));
    }
}

#[test]
fn handles_remain_clickable_beside_floating_cards_in_short_windows() {
    for axis in ["row", "column"] {
        let mut w = layout(
            &format!(
                r#"{{"type":"{axis}","padding":0,"children":[{{"type":"empty","size":90}},{{"type":"panes","gap":0}},{{"type":"empty","gap":0,"size":160}}]}}"#
            ),
            "panes",
        );
        let size = (1280., 680.);
        w.set_window(size, None);
        let s = paint(&w, size, None);
        let edges: Vec<_> = s.hits.iter().filter(|h| h.label.text() == "Resize panes").collect();
        assert_eq!(edges.len(), 2);
        for h in edges {
            let r = h.rect;
            let hit = s.hit(r.x + r.w / 2., r.y + r.h / 2.).unwrap();
            assert_eq!(hit.target, h.target, "{axis} at {r:?}");
        }
    }
}

#[test]
fn fixed_from_content_uses_the_measured_height() {
    let w = layout(
        r#"{"type":"column","children":[{"type":"panes"},{"type":"account","size":{"content":1},"gap":10}]}"#,
        "account",
    );
    let px = w.places().spot("account").unwrap().within.h.round();
    assert!(px > 0. && px < 300.);
    assert_eq!(
        button(&render(&w, 1280., 13.), "Fixed").target,
        target(&w, Press::Change("account".into(), Property::Fixed(px)))
    );
}

#[test]
fn a_drop_above_a_partially_scrolled_piece_stays_in_view() {
    let mut w = layout(r#"{"type":"panes"}"#, "panes");
    w.layouts.copies.editor.pieces = true;
    let size = (1280., 900.);
    let s = paint(&w, size, None);
    let row = target(&w, Press::Reorder("panes".into(), 0));
    let zone = s.hits.iter().filter(|h| h.target == row).max_by_key(|h| h.rect.w as usize).unwrap().rect;
    let view = s.layout_overlay.unwrap().body.view;
    let editor = &mut w.layouts.copies.editor;
    editor.scroll = zone.y - view.y + zone.h / 2.;
    editor.reorder_from = Some(1);
    editor.reorder_to = Some(0);
    let scrolled = paint(&w, size, None);
    assert_eq!(scrolled.layout_overlay.unwrap().body.offset, w.layouts.copies.editor.scroll);
    assert_eq!(fill(&scrolled, Rect { y: view.y, h: 2., ..zone }), Theme::light().ui.accent);
}
