use super::{SIDE, show, show_here};
use crate::model::workspace::tests::{connected, geometry, local, structured};

#[test]
fn the_unfocused_float_keeps_its_own_cell_geometry() {
    let mut w = connected(None, vec![structured("a", &["a", "b"], &[&["a"], &["b"]])]);
    show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[{"type":"panes","id":"base"}],"floats":[{"type":"panes","id":"over","width":400,"height":320}]}}"#,
    );
    let tab = w.layout.tabs()[1].id;
    w.focus_group(&"over".into());
    show_here(&mut w, tab);
    w.focus_group(&"base".into());
    let mut theme = crate::model::theme::Theme::dark();
    theme.pane.padding_x = 66.;
    let sizes = std::sync::Arc::new(
        [(
            "over".into(),
            crate::model::blocks::NodeMeasure {
                font: None,
                numbers: Default::default(),
                pane: theme.pane,
                covers: false,
            },
        )]
        .into(),
    );
    w.measure_layout(Default::default(), Some(&sizes));
    let (pane, rect) = w.pane_rects()[0];
    assert_eq!(rect, w.outside().spot("over").unwrap().content);
    assert_eq!(w.pane_at(pane, Some((rect.x + 20., rect.y + 20.))).unwrap().1.pad_x, 66.);
}

#[test]
fn the_viewer_uses_its_own_groups_width() {
    let mut w = connected(None, vec![structured("a", &["a"], &[&["a"]])]);
    show(&mut w, SIDE);
    w.focus_group(&"right".into());
    w.open_file(&local(), "src/main.rs").unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.focus_group(&"left".into());
    let mut theme = crate::model::theme::Theme::dark();
    theme.pane.padding_x = 66.;
    let sizes = std::sync::Arc::new(
        [(
            "right".into(),
            crate::model::blocks::NodeMeasure {
                font: None,
                numbers: Default::default(),
                pane: theme.pane,
                covers: false,
            },
        )]
        .into(),
    );
    w.measure_layout(Default::default(), Some(&sizes));
    w.relayout();
    let rect = w.outside().spot("right").unwrap().content;
    let inner = geometry().at_node(w.win(), &"right".into()).terminal_rect(rect);
    assert_eq!(w.viewers[&pane].cols, ((inner.w - 36.) / 8.).floor() as usize);
}
