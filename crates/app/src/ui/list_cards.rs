//! The lists a window's layout has (machines, files, agents) and the account,
//! each on the card of the column it is in, or on one of its own: its rows
//! scrolled in its own part of the card, and the column's own logo, note and
//! footer. Only the rows in view are drawn.

use super::canvas::Canvas;
use super::scene::{Item, Look, Scene, Target};
use super::sidebar::{self, ListedRows};
use super::sidebar_card;
use super::text::Fonts;
use crate::model::blocks::{Block, Holds, Place, Places, Spot};
use crate::model::layout::Rect;
use crate::model::sidebar::{AGENTS_LABEL, ListRows, Rows};
use crate::model::workspace::Workspace;
use std::rc::Rc;
use std::time::SystemTime;

/// A list where it is drawn.
struct List<'a> {
    place: &'a Place,
    block: Block,
    rows: Rc<Rows>,
    /// Where they scroll, under the agents' label.
    view: Rect,
    /// Their left and right edges.
    span: (f32, f32),
}

impl<'a> List<'a> {
    fn of(rows: &ListRows, places: &Places, place: &'a Place) -> Option<List<'a>> {
        let (block, spot) = (place.block.filter(|b| b.is_list())?, place.open()?);
        let rows = rows.get(block, &place.draws);
        let view = places.list_view(place, spot);
        let label = if rows.sticky_heading() { AGENTS_LABEL } else { 0.0 };
        let view = Rect { y: view.y + label, h: (view.h - label).max(0.0), ..view };
        Some(List { place, block, rows, view, span: sidebar_card::rows_span(spot.content) })
    }
}

/// A card paints its lists below its head and its account above it.
/// A column with only a head leaves each child to paint itself.
pub(super) fn draw(s: &mut Scene, rows: &ListRows, look: &Look, fonts: &mut Fonts, place: &Place) {
    let w = rows.workspace();
    if place.draws.card {
        draw_card(s, rows, look, fonts, place);
    }
    if !place.draws.head.is_empty() {
        draw_head(s, w, look, fonts, place);
    }
    if place.draws.card {
        let places = s.places.clone();
        for account in places.nodes_of(place).filter(|child| child.block == Some(Block::Account)) {
            draw_account(s, w, look, fonts, account);
        }
    } else if place.block.is_some_and(|b| b.is_list() || b == Block::Account) && !s.places.is_on_card(place) {
        draw_alone(s, rows, look, fonts, place);
    }
}

fn draw_card(s: &mut Scene, rows: &ListRows, look: &Look, fonts: &mut Fonts, card: &Place) {
    let Some(spot) = card.open() else { return };
    let (w, places) = (rows.workspace(), s.places.clone());
    // The rows of machines under the agents', wherever each is.
    let mut lists: Vec<List> = places.nodes_of(card).filter_map(|place| List::of(rows, &places, place)).collect();
    lists.sort_by_key(|list| list.block == Block::Agents);
    draw_lists(&mut Canvas { s, look, fonts }, w, &lists, Card { place: card, spot });
    // Where a pin or group dragged would go between rows.
    if let Some(line) = look.files.line.filter(|line| spot.content.contains(line.x, line.y)) {
        s.rect(line, look.theme.ui.accent, 1.0);
    }
    s.drawing = Some(card.id.clone());
}

/// The list or the account `place`, in no card but its own.
fn draw_alone(s: &mut Scene, rows: &ListRows, look: &Look, fonts: &mut Fonts, place: &Place) {
    let Some(spot) = place.open() else { return };
    let w = rows.workspace();
    if place.block == Some(Block::Account) {
        return draw_account(s, w, look, fonts, place);
    }
    let lists: Vec<List> = List::of(rows, &s.places, place).into_iter().collect();
    draw_lists(&mut Canvas { s, look, fonts }, w, &lists, Card { place, spot });
}

/// A card with lists on it.
struct Card<'a> {
    place: &'a Place,
    spot: Spot,
}

impl Card<'_> {
    /// What scrolled out of its lists is covered, in the cards' own colour:
    /// only a column of lists that nothing is under can be.
    fn covers_lists(&self, canvas: &Canvas, lists: &[List]) -> bool {
        !canvas.s.transparent()
            && self.place.layer == 0
            && self.place.kind == Holds::COLUMN
            && self.place.draws.card
            && canvas.look.dressed.is_none_or(|d| {
                !d.over_background
                    && !lists.iter().any(|list| d.window.nodes.get(&list.place.id).is_some_and(|n| n.over_background))
            })
    }
}

/// `lists`, each scrolled in its own view of `card`, and the agents' labels
/// over them.
fn draw_lists(c: &mut Canvas, w: &Workspace, lists: &[List], card: Card) {
    let covers = card.covers_lists(c, lists);
    for list in lists {
        c.s.drawing = Some(list.place.id.clone());
        let look = c.look.pointed_in(&list.place.id);
        let mut c = Canvas { s: c.s, look: &look, fonts: c.fonts };
        if list.place.id != card.place.id
            && let Some(spot) = list.place.open()
        {
            c.s.node_background(c.look, spot.content);
        }
        if !covers {
            c.s.items.push(Item::Clip(Some(list.view)));
        }
        if look.dressed.is_some() {
            c.s.read_area(list.view, look.theme.ui.text, None);
        }
        draw_rows(&mut c, w, list);
        if !covers {
            c.s.items.push(Item::Clip(None));
        }
    }
    if covers {
        sidebar_card::cover_scrolled_out(c.s, c.look, card.spot, &bands(lists, card.spot.slot));
    }
    for list in lists.iter().filter(|list| list.rows.sticky_heading()) {
        if let Some(label) = list.rows.placed.first() {
            let slot = list.place.spot.map_or(list.view, |spot| spot.slot);
            c.s.drawing = Some(list.place.id.clone());
            let look = c.look.pointed_in(&list.place.id);
            let listed = ListedRows { view: slot, span: list.span, now: SystemTime::now() };
            let mut c = Canvas { s: c.s, look: &look, fonts: c.fonts };
            sidebar::draw_row(&mut c, w, label, list.view.y - AGENTS_LABEL, &listed);
        }
    }
}

fn draw_rows(c: &mut Canvas, w: &Workspace, list: &List) {
    let first = c.s.hits.len();
    let (view, span) = (list.view, list.span);
    let listed = ListedRows { view, span, now: SystemTime::now() };
    let scroll = w.win().scroll_of(&list.place.id);
    if list.block == Block::Agents {
        let sticky = list.rows.sticky_heading();
        let label = if sticky { AGENTS_LABEL } else { 0. };
        let scroll = scroll.clamp(0.0, (list.rows.height - label - view.h).max(0.0));
        for p in list.rows.placed.iter().skip(usize::from(sticky)) {
            sidebar::draw_row(c, w, p, view.y + p.y - label - scroll, &listed);
        }
    } else {
        sidebar::draw_machine_rows(c, w, (&list.rows.placed, list.rows.height), scroll, &listed);
    }
    sidebar::clip_hits(&mut c.s.hits[first..], view);
}

/// The bands of a `column` over, between and under the views of `lists`.
fn bands(lists: &[List], column: Rect) -> Vec<(f32, f32)> {
    let mut views: Vec<Rect> = lists.iter().map(|list| list.view).collect();
    views.sort_by(|a, b| a.y.total_cmp(&b.y));
    let ends = std::iter::once(column.y).chain(views.iter().map(Rect::bottom));
    ends.zip(views.iter().map(|view| view.y).chain(std::iter::once(column.bottom()))).collect()
}

/// The empty band over the rows of `card`, where it is at the window's top:
/// level with the tab strip and under macOS's window buttons, it moves the
/// window. Its logo and its collapse button go over it.
fn draw_head(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, card: &Place) {
    let Some(spot) = card.spot else { return };
    let top = crate::model::sidebar_top::rows_top(w, card) - spot.slot.y;
    if spot.slot.y <= 0.0 || s.kind.bar == crate::model::layouts::window::Bar::Hidden {
        s.unnamed_area(Rect { h: top, ..spot.slot }, Target::MoveWindow);
    }
    super::logo::sidebar(s, w, look, fonts, card);
}

/// Where `account`, at `spot`, has its footer: at its own foot, or the foot of
/// the card it ends.
pub(super) fn footer_of(places: &Places, account: &Place, spot: Spot) -> Rect {
    let height = super::footer::HEIGHT;
    let ends_card = places.around(account).nth(1).filter(|card| card.draws.card && card.kind == Holds::COLUMN);
    match ends_card.and_then(|card| card.spot).filter(|card| card.slot.bottom() <= spot.slot.bottom()) {
        Some(card) => {
            let (left, right) = sidebar_card::rows_span(card.content);
            Rect::new(left, sidebar_card::foot(card.content, height), right - left, height)
        }
        None => Rect { y: spot.content.bottom() - height, h: height, ..spot.content },
    }
}

/// This machine and its buttons, and the note over them, at the foot of
/// `account`'s place.
fn draw_account(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, account: &Place) {
    let Some(spot) = account.spot else { return };
    s.drawing = Some(account.id.clone());
    let look = look.pointed_in(&account.id);
    if s.places.is_on_card(account)
        && let Some(spot) = account.open()
    {
        s.node_background(&look, spot.content);
    }
    let footer = footer_of(&s.places, account, spot);
    if look.dressed.is_some() {
        s.read_area(footer, look.theme.ui.text, None);
    }
    super::sidebar::note::draw(s, w, &look, fonts, footer);
    super::footer::draw(Canvas { s, look: &look, fonts }, w, footer, account.draws.pieces.as_deref());
}
