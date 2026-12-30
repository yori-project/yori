//! Offer dimensions along the parent axis and only the sides with neighbours.
use super::super::controls::{self, Button, HEIGHT, Switch, style};
use super::super::{
    Block, Canvas, Holds, Menu, Message, Node, Press, Property, Rect, Side, Theirs, Workspace, parent, target, tree,
    words,
};
use crate::model::blocks::Length;
use crate::model::layouts::editor::{Agents, MAX_SIZE, Terminal};

const STEP: f32 = 10.;
const INITIAL: f32 = 300.;
const ROW: f32 = 60.;

pub(in crate::ui::layout_editor) fn edges(w: &Workspace, node: &Node, neighbour: impl Fn(&Node) -> bool) -> Vec<Side> {
    let Some(parent) = parent(w, node) else { return vec![] };
    let (before, after) = match parent.holds {
        Holds::Row(_) => (Side::Left, Side::Right),
        Holds::Column(_) => (Side::Top, Side::Bottom),
        _ => return vec![],
    };
    let siblings = parent.nodes();
    let Some(index) = siblings.iter().position(|n| n.id == node.id) else { return vec![] };
    let mut sides = vec![];
    if siblings[..index].iter().any(&neighbour) {
        sides.push(before);
    }
    if siblings[index + 1..].iter().any(neighbour) {
        sides.push(after);
    }
    sides
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, area: Rect, node: &Node) -> f32 {
    let mut row = Rect { y: area.y + 10., h: HEIGHT, ..area };
    if let Some(parent) = parent(w, node)
        && matches!(parent.holds, Holds::Row(_) | Holds::Column(_))
    {
        let axis = if matches!(parent.holds, Holds::Row(_)) { words::width() } else { words::height() };
        row.y = size(c, w, row, node, axis);
        let sides = edges(w, node, |_| true);
        if !sides.is_empty() {
            let mut options = vec![(words::none(), Property::Edge(None))];
            for side in sides {
                options.push((super::super::menus::side_name(side), Property::Edge(Some(side))));
            }
            let r = field(c, row, words::edge(), 220.);
            choices(c, w, r, node, options);
            row.y += ROW;
        }
    }
    row.y = specific(c, w, row, node);
    let state = toggle(node, w.inspected_hidden(node), Property::Hidden);
    controls::switch(c, w, row, words::hidden(), state);
    row.bottom() + 10.
}

fn field(c: &mut Canvas, r: Rect, label: Message, desired: f32) -> Rect {
    divider(c, r);
    labelled(c, r, label, desired)
}

fn divider(c: &mut Canvas, r: Rect) {
    c.s.rect(Rect { y: r.bottom() + 12., h: 1., ..r }, c.ui().border, 0.);
}

fn labelled(c: &mut Canvas, r: Rect, label: Message, desired: f32) -> Rect {
    let ui = c.ui();
    let text = c.look.show(label);
    let font = style(c, ui.secondary);
    let width = (r.w - desired).max(c.measure(font, text.text()) + 8.).min(r.w * 0.42);
    c.fitted_shown(Rect { w: width - 4., ..r }, font, text);
    r.inset(0., 0., 0., width)
}

fn size(c: &mut Canvas, w: &Workspace, row: Rect, node: &Node, axis: Message) -> f32 {
    let size = w.inspected_size(node);
    let px = match size {
        Length::Fixed(px) => px,
        _ => INITIAL,
    };
    let r = labelled(c, row, axis, 260.);
    let can_cap = node.block().is_some_and(Block::has_content_height)
        && parent(w, node).is_some_and(|p| matches!(p.holds, Holds::Column(_)));
    let right = row.w.min(126.);
    let min_track = (c.look.ui_size * 8.).max(110.);
    let wrap = r.w < right + 8. + min_track;
    let track = if wrap { r } else { r.inset(0., right + 8., 0., 0.) };
    choices(c, w, track, node, vec![(words::rest(), Property::Rest), (words::fixed(), Property::Fixed(px))]);
    let mut stepper = Rect { x: r.right() - right, w: right, ..row };
    if wrap {
        stepper.y += ROW;
    }
    let mut last = row;
    if let Length::Fixed(px) = size {
        steps(c, w, stepper, node, px);
        last.y = stepper.y;
        stepper.y += ROW;
    }
    if can_cap {
        content(c, w, stepper, size);
        last.y = stepper.y;
    }
    divider(c, last);
    last.y + ROW
}

fn content(c: &mut Canvas, w: &Workspace, r: Rect, size: Length) {
    let ui = c.ui();
    let hit = target(w, Press::Menu(Menu::Content));
    let active = matches!(size, Length::Content { .. }) || c.look.hover.as_ref() == Some(&hit);
    c.s.rect(r, if active { ui.dialog_border } else { ui.field }, 10.);
    let label = c.look.show(words::content());
    let font = style(c, ui.text);
    if let Length::Content { share } = size {
        c.fitted_shown(r.inset(0., 42., 0., 7.), font, label.clone());
        let percentage = words::share(Theirs::number((share * 100.).round()));
        c.fitted_shown(r.inset(0., 0., 0., r.w - 42.), font, c.look.show(percentage));
    } else {
        controls::centered(c, r, font, label.clone());
    }
    c.s.hit_area(r, hit, label);
}

fn steps(c: &mut Canvas, w: &Workspace, r: Rect, node: &Node, px: f32) {
    let ui = c.ui();
    c.s.rect(r, ui.field, 17.);
    let changes =
        [(r.x, -STEP, words::less(), words::decrease()), (r.right() - 30., STEP, words::plus(), words::increase())];
    for (x, delta, mark, tip) in changes {
        let at = Rect { x, w: 30., ..r };
        let value = (px + delta).clamp(0., MAX_SIZE);
        let hit = target(w, Press::Change(node.id.clone(), Property::Fixed(value)));
        if c.look.hover.as_ref() == Some(&hit) {
            c.s.rect(at, ui.selected, 15.);
        }
        controls::centered(c, at, style(c, ui.text), c.look.show(mark));
        if value != px {
            c.s.hit_area(at, hit, c.look.show(tip));
        }
    }
    let current = c.look.show(words::pixels(Theirs::number(px)));
    controls::centered(c, r.inset(0., 26., 0., 26.), style(c, ui.text), current);
}

fn specific(c: &mut Canvas, w: &Workspace, row: Rect, node: &Node) -> f32 {
    match node.holds {
        Holds::Block(Block::Agents) => {
            let r = field(c, row, words::lists(), 242.);
            let options =
                vec![(words::window(), Property::Lists(Agents::Window)), (words::all(), Property::Lists(Agents::All))];
            choices(c, w, r, node, options);
        }
        Holds::Block(Block::Terminal) => {
            let r = field(c, row, words::shows(), 258.);
            let mut options = vec![];
            if !tree(w).walk().any(|n| n.id != node.id && n.block() == Some(Block::Terminal) && !n.draws.shows_chosen) {
                options.push((words::picked(), Property::Shows(Terminal::Picked)));
            }
            options.push((words::chosen(), Property::Shows(Terminal::Chosen)));
            choices(c, w, r, node, options);
        }
        Holds::Block(Block::Machines) => {
            let state = toggle(node, !node.draws.without_folders, Property::Folders);
            controls::switch(c, w, row, words::folders(), state);
            c.fitted_shown(Rect { y: row.bottom(), h: 22., ..row }, style(c, c.ui().label), c.look.show(words::pins()));
        }
        Holds::Row(_) | Holds::Column(_) => {
            controls::switch(c, w, row, words::card(), toggle(node, node.draws.card, Property::Card));
        }
        _ => return row.y,
    }
    row.y + ROW
}

fn toggle(node: &Node, on: bool, field: fn(bool) -> Property) -> Switch {
    Switch { on, action: Press::Change(node.id.clone(), field(!on)) }
}

fn choices(c: &mut Canvas, w: &Workspace, r: Rect, node: &Node, options: Vec<(Message, Property)>) {
    let buttons = options
        .into_iter()
        .map(|(text, field)| {
            let selected = w.layout_choice_selected(node, &field);
            let mut b = Button::new(c.look.show(text), Press::Change(node.id.clone(), field));
            b.selected = selected;
            b
        })
        .collect();
    controls::segment(c, w, r, buttons);
}
