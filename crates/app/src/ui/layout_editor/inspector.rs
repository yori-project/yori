//! Only show controls the file can express at this site.
use super::controls::{self, Button, Line, Switch};
use super::{Block, Canvas, Node, Press, Property, Rect, Workspace, form, pieces, tree, words};
use crate::language::{Message, Theirs};
use crate::model::blocks::{Holds, Length, Side};
use crate::model::layouts::editor::{Agents, MAX_SIZE, Terminal};

const STEP: f32 = 10.;
const INITIAL: f32 = 300.;

struct Setting {
    label: Message,
    field: Property,
    selected: bool,
}

impl Setting {
    fn new(label: Message, field: Property, selected: bool) -> Self {
        Self { label, field, selected }
    }
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, mut area: Rect, node: &Node) -> f32 {
    let path = tree(w).path_to(&|n| n.id == node.id);
    if let [.., parent, _] = path.as_slice()
        && let Some(edges) = edges(parent, node)
    {
        area.y = size(c, w, area, node);
        let mut line = Line::new(area);
        line.label(c, words::edge());
        let current = node.draws.edge;
        let none = Setting::new(words::none(), Property::Edge(None), current.is_none());
        choice(c, w, &mut line, node, none);
        for (side, label) in edges {
            let edge = Setting::new(label, Property::Edge(Some(side)), current == Some(side));
            choice(c, w, &mut line, node, edge);
        }
        area.y = line.bottom();
    }
    let hidden = w.inspected_hidden(node);
    let visibility = Setting::new(words::hidden(), Property::Hidden(!hidden), hidden);
    toggle(c, w, &mut area, node, visibility);
    area.y = specific(c, w, area, node);
    pieces::draw(c, w, area, node)
}

fn size(c: &mut Canvas, w: &Workspace, area: Rect, node: &Node) -> f32 {
    let mut line = Line::new(area);
    line.label(c, words::size());
    let size = w.inspected_size(node);
    let on = matches!(size, Length::Rest(_));
    choice(c, w, &mut line, node, Setting::new(words::rest(), Property::Rest, on));
    if let Length::Fixed(px) = size {
        let px = w.win().change_of(node).len.unwrap_or(px);
        if px > 0. {
            line.button(c, w, words::decrease(), Press::Change(node.id.clone(), Property::Fixed((px - STEP).max(0.))));
        }
        line.label(c, words::pixels(Theirs::number(px)));
        if px < MAX_SIZE {
            line.button(
                c,
                w,
                words::increase(),
                Press::Change(node.id.clone(), Property::Fixed((px + STEP).min(MAX_SIZE))),
            );
        }
    } else {
        line.button(c, w, words::fixed(), Press::Change(node.id.clone(), Property::Fixed(INITIAL)));
    }
    line.bottom()
}

fn edges(parent: &Node, node: &Node) -> Option<Vec<(Side, Message)>> {
    let (before, after) = match parent.holds {
        Holds::Row(_) => ((Side::Left, words::left()), (Side::Right, words::right())),
        Holds::Column(_) => ((Side::Top, words::top()), (Side::Bottom, words::bottom())),
        _ => return None,
    };
    let siblings = parent.nodes();
    let i = siblings.iter().position(|n| n.id == node.id)?;
    let mut sides = vec![];
    if i > 0 {
        sides.push(before);
    }
    if i + 1 < siblings.len() {
        sides.push(after);
    }
    Some(sides)
}

fn specific(c: &mut Canvas, w: &Workspace, mut area: Rect, node: &Node) -> f32 {
    let mut line = Line::new(area);
    let draws = &node.draws;
    match node.holds {
        Holds::Block(Block::Agents) => {
            line.label(c, words::lists());
            let window = Setting::new(words::window(), Property::Lists(Agents::Window), !draws.every_agent);
            let all = Setting::new(words::all(), Property::Lists(Agents::All), draws.every_agent);
            choice(c, w, &mut line, node, window);
            choice(c, w, &mut line, node, all);
            return line.bottom();
        }
        Holds::Block(Block::Terminal) => {
            line.label(c, words::shows());
            if !tree(w).walk().any(|n| n.id != node.id && n.block() == Some(Block::Terminal) && !n.draws.shows_chosen) {
                let picked = Setting::new(words::picked(), Property::Shows(Terminal::Picked), !draws.shows_chosen);
                choice(c, w, &mut line, node, picked);
            }
            let chosen = Setting::new(words::chosen(), Property::Shows(Terminal::Chosen), draws.shows_chosen);
            choice(c, w, &mut line, node, chosen);
            return line.bottom();
        }
        Holds::Block(Block::Machines) => {
            let folders =
                Setting::new(words::folders(), Property::Folders(draws.without_folders), !draws.without_folders);
            toggle(c, w, &mut area, node, folders);
        }
        Holds::Column(_) => {
            let card = Setting::new(words::card(), Property::Card(!draws.card), draws.card);
            toggle(c, w, &mut area, node, card);
        }
        _ => {}
    }
    area.y
}

fn toggle(c: &mut Canvas, w: &Workspace, area: &mut Rect, node: &Node, setting: Setting) {
    let action = Press::Change(node.id.clone(), setting.field);
    controls::switch(c, w, *area, setting.label, Switch { on: setting.selected, action });
    area.y += form::CONTROL + 4.;
}

fn choice(c: &mut Canvas, w: &Workspace, line: &mut Line, node: &Node, setting: Setting) {
    let mut button = Button::new(c.look.show(setting.label), Press::Change(node.id.clone(), setting.field));
    button.selected = setting.selected;
    line.choice(c, w, button);
}
