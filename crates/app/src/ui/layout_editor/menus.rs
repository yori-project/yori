//! Anchor popovers to the pressed control, including the edge plus.
use super::{
    BLOCKS, Canvas, Command, Menu, Message, Node, Press, Rect, Side, Theirs, Workspace, addable, canvas, controls,
    overlay::Scroll, pieces, preview, surface, target, title, toolbar, tree, words,
};
use crate::language::Shown;

const STEP: f32 = 34.;
const PAD: f32 = 10.;

struct Row {
    text: Shown,
    tip: Shown,
    press: Press,
    depth: usize,
}

impl Row {
    fn new(text: Shown, press: Press) -> Self {
        Self { tip: text.clone(), text, press, depth: 0 }
    }
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, window: Rect, node: &Node) -> Option<Scroll> {
    let editor = &w.layouts.copies.editor;
    let (menu, anchor) = editor.menu?;
    let rows = entries(c, w, node, menu);
    let sides = matches!(menu, Menu::Add(_) | Menu::Move(_));
    let extra = if sides { STEP + 6. } else { 0. };
    let height = (rows.len() as f32 * STEP + extra + PAD * 2.).min(window.h - 32.);
    let desired = if menu == Menu::More { 406. } else { 330. };
    let width = f32::min(desired, window.w - 24.);
    let x = anchor.x.min(window.w - width - 12.).max(12.);
    let below = anchor.bottom() + 6.;
    let y = if below + height < window.h - 10. { below } else { (anchor.y - height - 6.).max(10.) };
    let card = Rect::new(x, y, width, height);
    controls::card(c, w, card);
    let view = card.inset(PAD + extra, PAD, PAD, PAD);
    if let Menu::Add(side) | Menu::Move(side) = menu {
        let choices = [Side::Left, Side::Right, Side::Top, Side::Bottom].map(|edge| {
            let action = if matches!(menu, Menu::Add(_)) { Menu::Add(edge) } else { Menu::Move(edge) };
            let mut button = controls::Button::new(c.look.show(side_name(edge)), Press::ChooseSide(action));
            button.selected = edge == side;
            button
        });
        controls::segment(c, w, Rect { y: y + PAD, h: STEP, ..view }, choices.into());
    }
    Some(Scroll::draw(c, view, editor.menu_scroll, |c, r| {
        let mut at = Rect { h: STEP, ..r };
        for row in &rows {
            paint(c, w, at, row);
            at.y += STEP;
        }
        at.y
    }))
}

fn entries(c: &Canvas, w: &Workspace, node: &Node, menu: Menu) -> Vec<Row> {
    let row = |word, press| Row::new(c.look.show(word), press);
    match menu {
        Menu::Tree => outline(c, w, None),
        Menu::Move(side) => outline(c, w, Some((node, side))),
        Menu::Add(side) => {
            let mut rows = vec![row(words::at_side(side_name(side), title(node)), Press::Dismiss)];
            for kind in BLOCKS.into_iter().filter(|kind| addable(tree(w), *kind)) {
                let mut option = row(super::block_title(kind), Press::Add(node.id.clone(), kind, side));
                option.tip = c.look.show(words::add(Theirs::code(kind.as_str())));
                rows.push(option);
            }
            rows
        }
        Menu::More => actions(c, w, node),
        Menu::Content => (1..=10)
            .map(|step| {
                let percent = step * 10;
                let press = Press::Change(node.id.clone(), super::Property::Content(percent as f32 / 100.));
                row(words::share(Theirs::number(percent)), press)
            })
            .collect(),
        Menu::Pieces => pieces::available(node)
            .into_iter()
            .map(|piece| {
                let press = Press::Piece(node.id.clone(), pieces::Change::Include(piece));
                let name = pieces::name(piece);
                let mut row = Row::new(c.look.show(name.clone()), press);
                row.tip = c.look.show(words::add(name));
                row
            })
            .collect(),
        Menu::Changes => w
            .window_changes()
            .iter()
            .map(|change| Row::new(c.look.show(toolbar::description(w, change)), Press::Select(change.node.clone())))
            .collect(),
    }
}

fn actions(c: &Canvas, w: &Workspace, node: &Node) -> Vec<Row> {
    let row = |word, press| Row::new(c.look.show(word), press);
    let mut rows = vec![
        row(words::duplicate(), Press::Command(Command::DuplicateLayout)),
        row(words::save_as(), Press::Command(Command::SaveLayoutAs)),
    ];
    if super::movable(w, &node.id) {
        rows.push(row(words::move_beside(title(node)), Press::Menu(Menu::Move(super::add_side(w, node)))));
    }
    if w.editable_layout() && !w.window_changes().is_empty() {
        rows.push(row(words::save(), Press::Save));
    }
    rows.push(row(words::reset(), Press::Command(Command::ResetLayout)));
    rows.push(row(words::explain_reset(), Press::Dismiss));
    rows
}

fn outline(c: &Canvas, w: &Workspace, moving: Option<(&Node, Side)>) -> Vec<Row> {
    let places = w.places();
    let root = tree(w);
    root.walk()
        .filter(|node| moving.is_none_or(|(source, _)| super::gestures::can_land(source, &node.id)))
        .map(|node| {
            let tip = c.look.show(words::block(Theirs::name(node.id.as_str())));
            let text = preview::label(c, w, node, &places);
            let depth = root.path_to(&|n| n.id == node.id).len() - 1;
            let press = match moving {
                Some((source, side)) => Press::Move(source.id.clone(), node.id.clone(), side),
                None => Press::Select(node.id.clone()),
            };
            Row { text, tip, press, depth }
        })
        .collect()
}

fn paint(c: &mut Canvas, w: &Workspace, r: Rect, row: &Row) {
    let ui = c.ui();
    let hit = target(w, row.press.clone());
    let selected = matches!(&row.press, Press::Select(id) if *id == super::selected(w).id);
    if selected || (row.press != Press::Dismiss && c.look.hover.as_ref() == Some(&hit)) {
        c.s.rect(r, ui.selected, 9.);
    }
    let x = (r.x + 12. + row.depth as f32 * 16.).min(r.right() - 80.);
    if hit.draggable() {
        canvas::grip(c, x, r.y + STEP / 2., ui.label);
    }
    let ink = if row.press == Press::Dismiss { ui.label } else { ui.text };
    c.fitted_shown(r.inset(0., 8., 0., x - r.x + 15.), controls::style(c, ink), row.text.clone());
    c.s.hit_area(r, hit, row.tip.clone());
    if let Press::Select(id) = &row.press
        && let Some((to, side)) = &w.layouts.copies.editor.drop
        && id == to
    {
        surface::indicator(c, r, *side);
    }
}

pub(super) fn side_name(side: Side) -> Message {
    match side {
        Side::Left => words::left(),
        Side::Right => words::right(),
        Side::Top => words::top(),
        Side::Bottom => words::bottom(),
    }
}
