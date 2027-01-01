use super::*;

const WITHOUT_MIC: &str = r#"{"format":1,"root":{"type":"panes","bar":["driver"]}}"#;

#[test]
fn picking_a_layout_that_hides_presence_says_so_once_even_across_launches() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WITHOUT_MIC)]);
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("microphone"));
    w.reset_layout();
    pick(&mut w, "work", &[("work", WITHOUT_MIC)]);
    assert_eq!(w.win().layout_notice, None);
    let mut w = launched_again(&w);
    pick(&mut w, "work", &[("work", WITHOUT_MIC)]);
    assert_eq!(w.win().layout_notice, None);
    pick(&mut w, "lists", &[("lists", LISTS)]);
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("driving"));
}

#[test]
fn window_buttons_clear_the_pane_header_even_below_a_short_sibling() {
    use crate::model::{layout::Rect, sidebar_top};
    for root in [
        r#"{"type":"panes"}"#,
        r#"{"type":"column","padding":10,"children":[{"type":"panes"}]}"#,
        r#"{"type":"column","padding":0,"children":[{"type":"tabs","size":24},{"type":"panes","gap":0}]}"#,
    ] {
        let mut w = window();
        show(&mut w, &format!(r#"{{"format":1,"root":{root}}}"#));
        let before = w.outside().spot("panes").unwrap();
        w.win_mut().window_buttons = Some(Rect::new(18.0, 21.0, 68.0, 14.0));
        let room = sidebar_top::buttons_room(w.win()).unwrap();
        let after = w.outside().spot("panes").unwrap();
        assert_eq!(after.slot, before.slot);
        assert_eq!(after.content.bottom(), before.content.bottom());
        assert_eq!(after.content.y, before.content.y.max(room.bottom()), "{root}");
        w.win_mut().window_buttons = None;
        assert_eq!(w.outside().spot("panes"), Some(before));
    }
}

#[test]
fn window_buttons_leave_yoris_panes_in_place_with_the_sidebar_open_or_folded() {
    use crate::model::layout::Rect;
    let check = |w: &mut Workspace| {
        let panes = w.outside().spot("panes").unwrap();
        w.win_mut().window_buttons = Some(Rect::new(18.0, 21.0, 68.0, 14.0));
        assert_eq!(w.outside().spot("panes"), Some(panes));
        w.win_mut().window_buttons = None;
    };
    let mut w = window();
    check(&mut w);
    w.close_sidebar();
    check(&mut w);
}

const STACKED: &str = r#"{"format":1,"root":{"type":"stack","switcher":"top","children":[{"type":"agents"},{"type":"tabs"},{"type":"panes"}]}}"#;

#[test]
fn inactive_stack_entries_do_not_show_presence() {
    let mut w = window();
    show(&mut w, STACKED);
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("driving"));
}

#[test]
fn hidden_stack_children_leave_the_switcher() {
    for id in ["agents", "tabs"] {
        let mut w = window();
        show(&mut w, STACKED);
        w.run(Command::HideBlock, &[id.into()]).unwrap();
        let places = w.places();
        let stack = places.get("stack").unwrap();
        assert_eq!(places.nodes_of(stack).count(), 2);
        assert!(places.get(id).is_none());
        assert!(places.get("panes").is_some());
    }
}

#[test]
fn top_controls_start_beside_the_window_buttons() {
    for inset in [0., 10.] {
        for text in [STACKED, r#"{"format":1,"root":{"type":"tabs"}}"#] {
            let mut w = window();
            w.use_look(LookNumbers { inset, ..Default::default() });
            show(&mut w, text);
            w.win_mut().window_buttons = Some(crate::model::layout::Rect::new(10., 6., 75., 16.));
            let places = w.outside();
            let first = &places.drawn[0];
            let band = first.switcher.unwrap_or(first.spot.unwrap().content);
            assert!(band.x >= 85., "{band:?}");
        }
    }
}

#[test]
fn fully_covered_tabs_do_not_show_the_microphone() {
    let mut w = window();
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"column","children":[
        {"type":"tabs","floats":[{"type":"agents","width":{"share":1},"height":{"share":1}}]},
        {"type":"panes","bar":["driver"]}
    ]}}"#,
    );
    assert!(w.win().layout_notice.as_ref().unwrap().in_english().contains("microphone"));
}

#[test]
fn contrast_and_hidden_presence_are_both_said_on_the_first_pick() {
    let mut w = window();
    pick(&mut w, "work", &[("work", WITHOUT_MIC)]);
    assert!(w.warn_contrast());
    let notice = w.win().layout_notice.as_ref().unwrap().in_english();
    assert!(notice.contains("microphone") && notice.contains("hard to read"));
    let mut w = launched_again(&w);
    pick(&mut w, "work", &[("work", WITHOUT_MIC)]);
    assert!(!w.warn_contrast());
    assert_eq!(w.win().layout_notice, None);
}

#[test]
fn each_hidden_indicator_is_named_only_when_missing() {
    for (bar, strip, driver, mic) in [
        ("[]", "[]", true, true),
        (r#"["driver"]"#, "[]", false, true),
        ("[]", r#"["mic"]"#, true, false),
        (r#"["mic"]"#, "[]", true, false),
        (r#"["driver","mic"]"#, "[]", false, false),
    ] {
        let mut w = window();
        let text = r#"{"format":1,"root":{"type":"column","children":[{"type":"tabs","pieces":STRIP},{"type":"panes","bar":BAR}]}}"#.replace("BAR",bar).replace("STRIP",strip);
        show(&mut w, &text);
        let words = w.win().layout_notice.as_ref().map(|n| n.in_english()).unwrap_or_default();
        assert_eq!((words.contains("driving"), words.contains("microphone")), (driver, mic), "{text}: {words}");
    }
}

#[test]
fn a_float_covering_only_the_bar_hides_both_indicators() {
    let mut w = window();
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"panes","floats":[
        {"type":"agents","at":"top","width":{"share":1},"height":60}
    ]}}"#,
    );
    assert!(w.keyboard_pane().is_some());
    let notice = w.win().layout_notice.as_ref().unwrap().in_english();
    assert!(notice.contains("driving") && notice.contains("microphone"));
}

#[test]
fn visible_groups_can_supply_different_indicators() {
    let mut w = window();
    let layout =
        SIDE.replace("\"left\"", r#""left","bar":["driver"]"#).replace("\"right\"", r#""right","bar":["mic"]"#);
    show(&mut w, &layout);
    assert_eq!(w.tab_shown_by(&"right".into()), None);
    assert_eq!(w.win().layout_notice, None);
    let tab = w.layout.active().unwrap().id;
    w.focus_group(&"right".into());
    show_here(&mut w, tab);
    assert_eq!(w.pane_rects().len(), 2);
    let window = w.layout.current();
    w.warn_on_pick(window, "other");
    assert!(w.win().layout_notice.is_none());
}

#[test]
fn visible_empty_blocks_still_offer_their_indicators() {
    use crate::model::workspace::tests::structured;
    for block in ["panes", "terminal"] {
        let mut w = connected(None, vec![structured("pair", &["a"], &[&["a"]])]);
        w.on_sessions(vec![]);
        let text = r#"{"format":1,"root":{"type":"row","children":[
            {"type":"agents"},{"type":"BLOCK","bar":["driver","mic"]}
        ]}}"#
            .replace("BLOCK", block);
        show(&mut w, &text);
        assert!(w.pane_rects().is_empty());
        assert_eq!(w.win().layout_notice, None, "{block}");
    }
}

#[test]
fn an_empty_covered_terminal_does_not_supply_indicators() {
    let mut w = window();
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"terminal","shows":"chosen","floats":[
        {"type":"agents","at":"top","width":{"share":1},"height":60}
    ]}}"#,
    );
    assert!(w.win().layout_notice.is_some());
}

#[test]
fn the_bar_rule_alone_does_not_show_indicators() {
    let mut w = window();
    let mut g = w.win().geometry.unwrap();
    g.bar = 1.;
    g.theme_bar = 1.;
    w.set_geometry(g);
    show(&mut w, r#"{"format":1,"root":{"type":"panes"}}"#);
    assert!(w.win().layout_notice.is_some());
}

#[test]
fn exposing_only_the_top_border_does_not_show_the_bar() {
    let mut w = window();
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"panes","padding":0,"floats":[
        {"type":"agents","at":"top","y":1,"width":{"share":1},"height":30}
    ]}}"#,
    );
    let panes = w.outside().spot("panes").unwrap();
    assert_eq!(w.outside().spot("agents").unwrap().content.y, panes.content.y + 1.);
    assert!(w.win().layout_notice.is_some());
}
