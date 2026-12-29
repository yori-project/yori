use super::*;

fn after_closing_last_tab() -> T {
    let (mut w, pane) = crate::model::workspace::tests::connected_one();
    let tab = w.layout.tab_of(pane).unwrap().id;
    w.close_tab(tab).unwrap();
    w.take_effects();
    w.set_window((1440., 900.), None);
    let measured = geometry(&w, &Theme::dark(), (8., 20.));
    w.set_geometry(measured);
    assert!(w.layout.tabs().is_empty());
    w
}

#[test]
fn connected_empty_panes_offer_a_centered_new_tab_menu() {
    let w = after_closing_last_tab();
    let s = scene(&w);
    let card = s.places.first(crate::model::blocks::Block::Panes).unwrap().content;
    let hit = s.hit(card.x + card.w / 2., card.y + card.h / 2.).expect("button at the centre");
    assert_eq!(hit.label.text(), "New tab");
}

#[test]
fn both_empty_terminal_blocks_offer_a_selector() {
    let w = showing(
        r#"{"type":"row","children":[
        {"id":"one","type":"terminal","shows":"chosen"},
        {"id":"two","type":"terminal","shows":"picked"}]}"#,
    );
    let s = scene(&w);
    for (node, label) in [("one", "Choose a terminal"), ("two", "Select an agent")] {
        let card = s.places.spot(node).unwrap().content;
        let hit = s.hit(card.x + card.w / 2., card.y + card.h / 2.).expect(node);
        assert_eq!(hit.label.text(), label);
    }
}

fn open_at_button(w: &mut Workspace, node: &str) -> Scene {
    let before = scene(w);
    let button = before
        .hits
        .iter()
        .find_map(|h| match &h.target {
            Target::BlockMenu(id, rect) if id.as_str() == node => Some(*rect),
            _ => None,
        })
        .unwrap();
    w.open_block_menu(node.into(), button).unwrap();
    let after = scene(w);
    let card = after.hits.iter().find(|h| h.target == Target::NewTabCard).unwrap().rect;
    assert_eq!(card.x, button.x);
    assert_eq!(card.y, button.bottom() + 6.);
    assert_eq!(after.hit(1., 1.).unwrap().target, Target::NewTabOutside);
    after
}

#[test]
fn inline_new_tab_opens_below_the_button_and_starts_a_terminal() {
    let mut w = after_closing_last_tab();
    let node = w.placement().views().tab.as_ref().unwrap().node().clone();
    let s = open_at_button(&mut w, node.as_str());
    assert!(s.hits.iter().any(|h| matches!(h.target, Target::NewTabItem(..))));
    let rows = w.menu_rows(w.win().new_tab_menu.as_ref().unwrap());
    let terminal = rows
        .iter()
        .position(|r| matches!(r.kind, crate::model::workspace::quick_actions::NewTabRowKind::Terminal))
        .unwrap();
    w.new_tab_menu_pick(Some(terminal)).unwrap();
    assert!(w.win().new_tab_menu.is_none());
    assert_eq!(w.layout.tabs().len(), 1);
}

#[test]
fn chosen_offers_running_terminals_and_search_and_picked_explains_an_empty_list() {
    let mut w = showing(
        r#"{"type":"row","children":[
        {"id":"one","type":"terminal","shows":"chosen"},
        {"id":"two","type":"terminal","shows":"picked"}]}"#,
    );
    let s = open_at_button(&mut w, "two");
    assert!(
        s.items.iter().any(|item| matches!(item, Item::Text { text, .. } if text.text() == "No agents running yet"))
    );
    w.win_mut().new_tab_menu = None;
    let s = open_at_button(&mut w, "one");
    let rows: Vec<_> = s.hits.iter().filter(|h| matches!(h.target, Target::NewTabItem(..))).collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2].label.text(), "Jump anywhere");
    w.new_tab_menu_step(-1);
    w.new_tab_menu_pick(None).unwrap();
    assert!(w.win_mut().jump.take().is_some());
    open_at_button(&mut w, "one");
    w.new_tab_menu_pick(Some(1)).unwrap();
    assert!(w.keyboard_pane().is_some());
    assert!(w.placement().views().blocks.iter().any(|(_, v)| v.node().as_str() == "one"));
}
