//! Convert a flat component sequence into native rows. All controls
//! participate in the same bounded pagination and focus model.
use super::*;
use crate::panel::{
    Page,
    protocol::{Item, List, View},
};

enum Row<'a> {
    Label(&'a str, bool),
    Section(&'a str, &'a [Item]),
    Input(u16, &'a str, &'a str, bool, &'a [Item]),
    Labels(Vec<Message>),
    Lanes(&'a [List]),
    Cards(&'a [List], usize, u16),
    Items(Vec<Option<&'a Item>>),
}

/// The height kept below the controls for the buttons between their pages.
const PAGES: f32 = 41.0;
const PAGE_BUTTON: f32 = 28.0;

/// `view` in `rect`, over as many pages as it needs.
pub(super) fn draw(c: &mut Canvas, panel: &Panel, rect: Rect, view: &View) {
    let available = (rect.h - PAGES).max(STEP);
    let rows = layout(&view.components);
    let pages = pages(&rows, available);
    let page = match panel.page {
        Page::Number(index) => index.min(pages.len() - 1),
        Page::Reveal(id) => pages
            .iter()
            .position(|range| rows[range.clone()].iter().any(|row| matches!(row, Row::Input(key,..) if id == *key)))
            .unwrap_or_default(),
    };
    let mut y = rect.y;
    for row in &rows[pages[page].clone()] {
        let h = height(row, available);
        draw_row(c, panel, Rect { y, h: h - 6.0, ..rect }, row, view.turn);
        y += h;
    }
    let nav = Rect { y: rect.y + available, w: (rect.w - 6.0) / 2.0, h: PAGE_BUTTON, ..rect };
    if page > 0 {
        button(c, nav, Hit::Page(page - 1), words::previous(), panel)
    }
    if page + 1 < pages.len() {
        button(c, Rect { x: nav.right() + 6.0, ..nav }, Hit::Page(page + 1), words::next(), panel)
    }
}

fn layout(components: &[Component]) -> Vec<Row<'_>> {
    let mut rows = vec![];
    let mut components = components.iter().peekable();
    while let Some(component) = components.next() {
        match component {
            Component::Section { label, items } => rows.push(Row::Section(label, items)),
            Component::Heading { label } => rows.push(Row::Label(label, true)),
            Component::Text { label } => rows.push(Row::Label(label, false)),
            Component::Input { id, label, value, multiline, enter } => {
                let actions = match components.peek() {
                    Some(Component::Actions { items }) if enter.is_some() => {
                        components.next();
                        items.as_slice()
                    }
                    _ => &[],
                };
                rows.push(Row::Input(*id, label, value, *multiline, actions));
            }
            Component::Actions { items } => rows.push(Row::Items(items.iter().map(Some).collect())),
            Component::List { label, items } => columns(&mut rows, &[(label, items)]),
            Component::Columns { lists } => {
                let groups: Vec<_> = lists.iter().map(|l| (l.label.as_str(), l.items.as_slice())).collect();
                columns(&mut rows, &groups);
            }
            Component::Board { lists, selected } => {
                rows.push(Row::Lanes(lists));
                let count = lists.iter().map(|l| l.items.len()).max().unwrap_or_default();
                rows.extend((0..count).map(|index| Row::Cards(lists, index, *selected)));
            }
        }
    }
    rows
}

fn columns<'a>(rows: &mut Vec<Row<'a>>, groups: &[(&str, &'a [Item])]) {
    rows.push(Row::Labels(
        groups.iter().map(|(s, items)| joined(Theirs::name(*s), Theirs::number(items.len()))).collect(),
    ));
    let count = groups.iter().map(|(_, items)| items.len()).max().unwrap_or_default();
    for index in 0..count {
        rows.push(Row::Items(groups.iter().map(|(_, items)| items.get(index)).collect()));
    }
}

fn pages(rows: &[Row], available: f32) -> Vec<std::ops::Range<usize>> {
    let mut pages = vec![];
    let mut start = 0;
    let mut used = 0.0;
    for (index, row) in rows.iter().enumerate() {
        let h = height(row, available);
        if used + h > available && index > start {
            pages.push(start..index);
            start = index;
            used = 0.0;
        }
        used += h;
    }
    pages.push(start..rows.len());
    pages
}

fn height(row: &Row, available: f32) -> f32 {
    match row {
        Row::Section(..) => 44.0_f32.min(available),
        Row::Input(_, _, _, true, _) => (available * 0.28).clamp(72.0, 192.0).min(available),
        Row::Input(..) => 60.0_f32.min(available),
        _ => STEP,
    }
}

fn draw_row(c: &mut Canvas, panel: &Panel, rect: Rect, row: &Row, turn: u64) {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size, colour: c.ui().text };
    match row {
        Row::Label(value, heading) => {
            let text = if *heading {
                Type { face: Face::UiSemibold, size: set.size + 3.0, ..set }
            } else {
                Type { colour: c.ui().secondary, ..set }
            };
            let value = c.look.show(Theirs::typed(*value));
            c.fitted_shown(rect, text, value);
        }
        Row::Section(label, items) => {
            let header = Rect { y: rect.y + 8., h: rect.h - 8., ..rect };
            let area = inline_actions(c, panel, header, turn, items);
            c.s.rect(Rect { h: 1., ..rect }, c.ui().dialog_border, 0.);
            section(c, area, label);
        }
        Row::Input(id, label, value, multi, items) => {
            let field = inline_actions(c, panel, rect, turn, items);
            editor(c, panel, field, Field::Input(*id), (Theirs::name(*label).into(), value, *multi));
        }
        Row::Lanes(lanes) => {
            for (i, lane) in lanes.iter().enumerate() {
                let title = joined(Theirs::name(&lane.label), Theirs::number(lane.items.len()));
                button(c, cell(rect, lanes.len(), i), Hit::Lane(lane.id), title, panel);
            }
        }
        Row::Cards(lanes, index, selected) => {
            for (i, lane) in lanes.iter().enumerate() {
                let area = cell(rect, lanes.len(), i);
                if let Some(card) = lane.items.get(*index) {
                    if card.id == *selected {
                        c.s.rect(
                            Rect { x: area.x - 2., y: area.y - 2., w: area.w + 4., h: area.h + 4. },
                            c.ui().accent,
                            8.,
                        );
                    }
                    button(c, area, Hit::Button(turn, card.id), Theirs::name(&card.label), panel);
                } else {
                    let target = Target::Panel(panel.generation, Hit::Lane(lane.id));
                    if panel.drag.is_some() {
                        c.s.boxed(area, c.ui().selected, c.ui().focus, 1., 6.);
                        let name = c.look.show(Theirs::name(&lane.label));
                        c.fitted_shown(area, set, name);
                    }
                    c.s.unnamed_area(area, target);
                }
            }
        }
        Row::Labels(labels) => {
            for (i, label) in labels.iter().enumerate() {
                let label = c.look.show(label.clone());
                c.fitted_shown(cell(rect, labels.len(), i), Type { colour: c.ui().muted, ..set }, label);
            }
        }
        Row::Items(items) => draw_items(c, panel, rect, turn, items),
    }
}

fn draw_items(c: &mut Canvas, panel: &Panel, rect: Rect, turn: u64, items: &[Option<&Item>]) {
    for (i, item) in items.iter().enumerate() {
        if let Some(item) = item {
            button(c, cell(rect, items.len(), i), Hit::Button(turn, item.id), Theirs::name(&item.label), panel);
        }
    }
}

fn section(c: &mut Canvas, rect: Rect, label: &str) {
    let title = Type { face: Face::UiSemibold, size: c.look.ui_size + 3., colour: c.ui().text };
    c.s.rect(Rect { x: rect.x, y: rect.y + 5., w: 3., h: rect.h - 10. }, c.ui().accent, 1.5);
    let label = c.look.show(Theirs::name(label));
    c.fitted_shown(Rect { x: rect.x + 11., w: rect.w - 14., ..rect }, title, label);
}

fn inline_actions(c: &mut Canvas, panel: &Panel, mut rect: Rect, turn: u64, items: &[Item]) -> Rect {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size, colour: c.ui().text };
    let max = rect.w * if items.len() == 1 { 0.45 } else { 0.30 };
    let h = rect.h.min(34.);
    for item in items.iter().rev() {
        let width = (c.measure(set, &item.label) + 28.).max(62.).min(max);
        let control = Rect { x: rect.right() - width, w: width, y: rect.bottom() - h, h };
        button(c, control, Hit::Button(turn, item.id), Theirs::name(&item.label), panel);
        rect.w -= width + 6.;
    }
    rect
}

fn cell(row: Rect, count: usize, i: usize) -> Rect {
    let width = (row.w + 6.0) / count as f32;
    Rect { x: row.x + width * i as f32, w: width - 6.0, ..row }
}

#[test]
fn long_views_keep_all_rows_reachable_on_short_windows() {
    let rows: Vec<_> = (1..=8).map(|id| Row::Input(id, "Field", "", true, &[])).collect();
    for room in [40.0, 180.0, 640.0] {
        let pages = pages(&rows, room);
        assert_eq!(pages.iter().cloned().flatten().collect::<Vec<_>>(), (0..8).collect::<Vec<_>>());
        assert!(pages.iter().all(|range| rows[range.clone()].iter().map(|r| height(r, room)).sum::<f32>() <= room));
    }
}

#[test]
fn every_page_of_cards_retains_empty_drop_destinations() {
    let board = Component::Board {
        selected: 1,
        lists: vec![
            List { id: 1, label: "A".into(), items: (1..=25).map(|id| Item { id, label: id.to_string() }).collect() },
            List { id: 2, label: "B".into(), items: vec![] },
        ],
    };
    let components = [board];
    let rows = layout(&components);
    let pages = pages(&rows, STEP * 4.);
    assert!(pages.len() > 1);
    for range in &pages[1..] {
        let Row::Cards(lanes, _, _) = &rows[range.start] else { panic!() };
        assert_eq!(lanes[1].id, 2);
        assert!(lanes[1].items.is_empty());
    }
}
