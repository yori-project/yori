//! A folded part of the window: a strip of icons, a group for each block in
//! it. The sidebar's is the rail: a chip per machine, the people and the
//! agents, and the account's buttons at the foot. Its own module as the other
//! way what is in it is drawn.

use super::icons::{agents_icon, device, machine_icon, plus, star, state_colour};
use super::{text, text_size};
use crate::language::Theirs;
use crate::language::messages::{blocks as names, sidebar, words};
use crate::model::blocks::{self, Block, Draws, LayoutPiece as Piece, Place};
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::sidebar::Section;
use crate::model::sidebar::{self as rows};
use crate::model::sidebar_top;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::canvas::Canvas;
use crate::ui::logo;
use crate::ui::row_look;
use crate::ui::scene::{Look, Scene, Target, baseline, cog};
use crate::ui::text::{Face, Fonts};

/// A rail icon's chip: as wide as the rail's content, and square; the
/// logo's mark is one too (`logo::rail`).
pub(crate) const RAIL_CHIP: f32 = blocks::RAIL_CONTENT;
/// From one chip to the next.
const ITEM: f32 = RAIL_CHIP + 4.0;

/// The folded `place`: down its strip where that is upright, else along it.
pub(crate) fn strip(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, place: &Place) {
    let Some(spot) = place.spot else { return };
    let places = s.places.clone();
    let held = places.blocks_in(place);
    let mut c = Canvas { s, look, fonts };
    if spot.slot.w > spot.slot.h {
        let mut chips = Chips { at: spot.content, along: true };
        unfold_chip(&mut c, &mut chips, place);
        for (block, _) in held {
            named_chip(&mut c, &mut chips, place, block);
        }
        return;
    }
    rail(&mut c, w, place, &held);
}

/// Where the next chip goes.
struct Chips {
    /// What is left for them.
    at: Rect,
    /// Side by side.
    along: bool,
}

impl Chips {
    /// The next one's place, while there is room for it.
    fn next(&mut self) -> Option<Rect> {
        let chip = Rect::new(self.at.x, self.at.y, RAIL_CHIP, RAIL_CHIP);
        if (self.along && self.at.w < RAIL_CHIP) || (!self.along && self.at.h < RAIL_CHIP) {
            return None;
        }
        self.at = match self.along {
            true => Rect { x: self.at.x + ITEM, w: self.at.w - ITEM, ..self.at },
            false => Rect { y: self.at.y + ITEM, h: self.at.h - ITEM, ..self.at },
        };
        Some(chip)
    }
}

/// An upright strip: from level with the panes' top, below macOS's window
/// buttons, what is in it that has no icons of its own, each machine as its
/// state dot over its first two letters (this machine its dot alone; the
/// starred one marked), "Shared with you" and Agents with their counts, and at
/// the foot settings and "+ Add machine". Each has its tooltip: a machine's is
/// its name, then its row's.
fn rail(c: &mut Canvas, w: &Workspace, place: &Place, held: &[(Block, &Draws)]) {
    let Some(content) = place.spot.map(|spot| spot.content) else { return };
    let mut chips = Chips { at: content, along: false };
    if !place.draws.head.contains(&Piece::Logo) {
        unfold_chip(c, &mut chips, place);
    } else {
        logo::rail(c.s, w, c.look, c.fonts, place);
        chips.at.y = sidebar_top::rows_top(w, place);
    }
    let machines = held.iter().any(|(block, _)| matches!(block, Block::Machines | Block::Files));
    let own_icons = [Block::Machines, Block::Files, Block::Agents, Block::Account, Block::Empty];
    for (block, _) in held.iter().filter(|(block, _)| !own_icons.contains(block)) {
        named_chip(c, &mut chips, place, *block);
    }
    let account = foot_buttons(held);
    let end = match account.len() {
        0 => content.bottom(),
        count => content.bottom() - RAIL_CHIP - ITEM * (count - 1) as f32,
    };
    let counts = counts(w, held);
    // Room for the machines, then "Shared with you" and Agents above the foot.
    let machines_end = end - 8.0 - counts.iter().flatten().count() as f32 * ITEM;
    if machines {
        chips.at.h = machines_end - chips.at.y;
        machine_chips(c, w, &mut chips);
    }
    let mut y = machines_end + 4.0;
    for counted in counts.into_iter().flatten() {
        count_chip(c, Rect::new(content.x, y, RAIL_CHIP, RAIL_CHIP), &counted);
        y += ITEM;
    }
    for (i, button) in account.into_iter().enumerate() {
        account_chip(c, w, Rect::new(content.x, end + ITEM * i as f32, RAIL_CHIP, RAIL_CHIP), button);
    }
}

/// The chip that unfolds a strip with no logo to do it.
fn unfold_chip(c: &mut Canvas, chips: &mut Chips, place: &Place) {
    let Some(r) = chips.next() else { return };
    let target = logo::fold_target(c.s, place);
    rail_chip(c.s, c.look, r, c.look.hover.as_ref() == Some(&target));
    logo::panel_icon(c.s, r, c.look.theme.ui.label);
    c.s.hit_area(r, target, c.look.show(names::unfold()));
}

/// `block` by the first letters of its name: a press unfolds `place`.
fn named_chip(c: &mut Canvas, chips: &mut Chips, place: &Place, block: Block) {
    let Some(r) = chips.next() else { return };
    let ui = &c.look.theme.ui;
    let target = logo::fold_target(c.s, place);
    rail_chip(c.s, c.look, r, false);
    let name = c.look.show(block.title());
    let letters: String = name.text().chars().take(2).collect();
    let size = text_size(c.look) * 11.0 / 13.0;
    let x = (r.x + (r.w - c.fonts.measure(Face::UiSemibold, size, &letters)) / 2.0).round();
    let b = baseline(c.fonts, Face::UiSemibold, size, r.y, r.h);
    text(c.s, x, b, Face::UiSemibold, size, ui.label, c.look.show(Theirs::initials(letters)));
    c.s.hit_area(r, target, name);
}

fn machine_chips(c: &mut Canvas, w: &Workspace, chips: &mut Chips) {
    for m in w.machines.visible_owned() {
        if chips.at.h < ITEM {
            break;
        }
        let Some(r) = chips.next() else { break };
        machine_chip(c, w, m, r);
    }
}

fn machine_chip(c: &mut Canvas, w: &Workspace, m: &MachineView, r: Rect) {
    let (s, look, fonts) = (&mut *c.s, c.look, &mut *c.fonts);
    let ui = &look.theme.ui;
    let small = text_size(look) * 11.0 / 13.0;
    let cx = r.x + RAIL_CHIP / 2.0;
    let target = Target::RailMachine(m.id.clone());
    rail_chip(s, look, r, look.hover.as_ref() == Some(&target));
    let local = m.kind == crate::model::machines::Kind::Local;
    // Its icon in its state's colour, this machine's alone.
    let iy = if local { r.y + (r.h - 16.0) / 2.0 } else { r.y };
    machine_icon(s, device(m), cx - 8.0, iy, 16.0, state_colour(look, &m.reach));
    if w.machines.starred().id == m.id {
        star(s, cx + 7.0, r.y - 1.0, 9.0, true, ui.focus.with_alpha(1.0));
    }
    if w.is_marked_for_setup(&m.id) {
        s.dot(r.right() - 4.0, r.y + 4.0, 6.0, ui.accent);
    }
    if !local {
        let two: String = m.name.chars().filter(|c| c.is_alphanumeric()).take(2).collect();
        let x = (cx - fonts.measure(Face::UiSemibold, small, &two) / 2.0).round();
        let colour = if m.reach.dimmed() { ui.label } else { ui.secondary };
        let b = baseline(fonts, Face::UiSemibold, small, r.y + 14.0, 16.0);
        text(s, x, b, Face::UiSemibold, small, colour, look.show(Theirs::initials(two)));
    }
    s.hit_area(r, target, look.show(m.rail_tooltip(w.machines.direct_paths)));
}

/// How many there are in a section, and how many of them need the person.
struct Counted {
    section: Section,
    count: usize,
    needing: usize,
}

fn counts(w: &Workspace, held: &[(Block, &Draws)]) -> [Option<Counted>; 2] {
    let shared = held.iter().any(|(b, d)| *b == Block::Machines && d.includes(Piece::Sessions));
    let count = w.machines.shared().map(|m| m.shared_sessions().len()).sum();
    let shared = (shared && count > 0).then_some(Counted { section: Section::Shared, count, needing: 0 });
    let agents = held.iter().find(|(b, _)| *b == Block::Agents).and_then(|(_, draws)| {
        let listed = rows::rail_agents(w, draws);
        let count = listed.len();
        let needing = crate::model::agent_list::needing_you(&listed);
        (count > 0).then_some(Counted { section: Section::Agents, count, needing })
    });
    [shared, agents]
}

fn count_chip(c: &mut Canvas, r: Rect, counted: &Counted) {
    let (s, look, fonts) = (&mut *c.s, c.look, &mut *c.fonts);
    let ui = &look.theme.ui;
    let small = text_size(look) * 11.0 / 13.0;
    let cx = r.x + RAIL_CHIP / 2.0;
    let target = if counted.section == Section::Shared { Target::RailShared } else { Target::RailAgents };
    rail_chip(s, look, r, look.hover.as_ref() == Some(&target));
    if counted.section == Section::Shared {
        people(s, cx - 7.0, r.y + 2.0, 14.0, ui.label);
    } else {
        agents_icon(s, cx - 7.0, r.y + 2.0, 14.0, ui.label);
    }
    let count = look.show(Theirs::number(counted.count));
    let cw = fonts.measure(Face::Ui, small, count.text());
    // The count turns the needs-you red while any agent needs you.
    let red = counted.needing > 0;
    text(
        s,
        (cx - cw / 2.0).round(),
        baseline(fonts, Face::Ui, small, r.y + 18.0, 14.0),
        Face::Ui,
        small,
        if red { ui.needs_you_text } else { ui.label },
        count,
    );
    let label = words::joined(counted.section.label(), Theirs::number(counted.count));
    let label = if red { words::listed(label, sidebar::need_you(counted.needing as u64)) } else { label };
    s.hit_area(r, target, look.show(label));
}

/// Keep the account's button order when its row becomes a rail.
fn foot_buttons(held: &[(Block, &Draws)]) -> Vec<Piece> {
    let Some((_, draws)) = held.iter().find(|(block, _)| *block == Block::Account) else { return Vec::new() };
    let order = draws.pieces.as_deref().unwrap_or(&[Piece::AddMachine, Piece::Settings]);
    order.iter().copied().filter(|p| matches!(p, Piece::AddMachine | Piece::Settings)).collect()
}

fn account_chip(c: &mut Canvas, w: &Workspace, at: Rect, button: Piece) {
    let (s, look) = (&mut *c.s, c.look);
    let ui = &look.theme.ui;
    let cx = at.x + RAIL_CHIP / 2.0;
    if button == Piece::AddMachine {
        rail_chip(s, look, at, look.hover == Some(Target::AddMachine));
        plus(s, cx, at.y + RAIL_CHIP / 2., 15., ui.label);
        s.hit_area(at, Target::AddMachine, look.show(Command::ConnectMachine.title()));
        return;
    }
    rail_chip(s, look, at, look.hover == Some(Target::Settings));
    cog(s, cx, at.y + RAIL_CHIP / 2.0, 15.0, ui.label);
    crate::ui::update_pill::rail_dot(s, w, look, at);
    let settings = with_keys(Command::Settings.title(), w.keymap.label(Command::Settings));
    s.hit_area(at, Target::Settings, look.show(settings));
}
/// Behind a rail icon at `r`: floating, a chip of the cards' colour on the
/// desk (the rail has no card), the hover grey while `hovered`; flush, the
/// hover fill alone.
fn rail_chip(s: &mut Scene, look: &Look, r: Rect, hovered: bool) {
    let ui = &look.theme.ui;
    match (&look.theme.chrome, hovered) {
        (Some(_), _) => s.rect(r, if hovered { ui.selected } else { ui.window }, row_look::RADIUS),
        (None, true) => s.rect(r, ui.selected.with_alpha(0.6), 7.0),
        (None, false) => {}
    }
}

/// Two people, side by side: "Shared with you" (the rail).
fn people(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = crate::ui::files::STROKE;
    for (hx, r) in [(9.0, 3.5), (16.5, 3.0)] {
        let (cx, cy) = (x + hx * k, y + 8.0 * k);
        s.boxed(Rect::new(cx - r * k, cy - r * k, 2.0 * r * k, 2.0 * r * k), Rgba::default(), colour, stroke, r * k);
    }
    s.line((x + 3.0 * k, y + 20.0 * k), (x + 9.0 * k, y + 14.5 * k), stroke, colour);
    s.line((x + 9.0 * k, y + 14.5 * k), (x + 15.0 * k, y + 20.0 * k), stroke, colour);
    s.line((x + 16.5 * k, y + 14.0 * k), (x + 21.0 * k, y + 19.0 * k), stroke, colour);
}
