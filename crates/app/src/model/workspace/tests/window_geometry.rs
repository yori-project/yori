use crate::model::layout::Rect;
use crate::model::workspace::Geometry;

pub(in crate::model::workspace) fn geometry() -> Geometry {
    Geometry {
        pane_area: Some(Rect::new(268.0, 44.0, 1164.0, 848.0)),
        cell_w: 8.0,
        cell_h: 20.0,
        gap: 6.0,
        border: 1.0,
        bar: 25.0,
        theme_bar: 25.0,
        pad_y: 10.0,
        pad_x: 14.0,
        chat: None,
        shells: None,
    }
}
