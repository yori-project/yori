//! The new-tab menu (app-agents.md, "The agent catalog"): from
//! the strip's `+` or `tab.new-menu`, a terminal first, then the agents
//! installed on the focused pane's machine, numbered 1–9. Its look is
//! built from the window's colours and the Share dialog's: a 260 px card
//! under the `+`, in the dialog's fill and border, radius 10, its rows the
//! sidebar's (30 px, radius 7, the selected fill), each with its icon (the
//! terminal window icon, or the agent's own mark at 16 px), its name, and
//! its key at the right.

use super::menu_look::{self, Lit};
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::language::messages::sidebar;
use crate::language::{Shown, Theirs};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::workspace::{MenuItem, NewTabMenu, Workspace};

/// The card's width.
pub const WIDTH: f32 = 260.0;
/// A row's height.
pub const ROW: f32 = 34.0;
/// The header's height ("New tab on build").
const HEADER: f32 = 26.0;
/// The card's padding.
const PAD: f32 = 6.0;

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what (as `jump`'s)
fn text(
    s: &mut Scene,
    fonts: &Fonts,
    face: Face,
    size: f32,
    x: f32,
    y: f32,
    h: f32,
    colour: crate::model::theme::Rgba,
    t: Shown,
) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t,
    });
}

/// Draw `menu` over everything under the strip's `+` (or the strip's
/// right end), with its hits on top: a click on an item picks it, a click
/// outside closes it.
pub fn draw(s: &mut Scene, w: &Workspace, menu: &NewTabMenu, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let small = base * 11.0 / 13.0;
    let (ww, wh) = s.size;
    s.hit_area(Rect::new(0.0, 0.0, ww, wh), Target::NewTabOutside, "");
    let items = w.new_tab_items(&menu.machine);
    let looking = w.installs.looking(&menu.machine);
    let none = !looking && items.len() == 1;
    let note = looking || none;
    let height = PAD + HEADER + items.len() as f32 * ROW + if note { ROW } else { 0.0 } + PAD;
    let anchor = s.new_tab.unwrap_or(Rect::new(ww - WIDTH - 8.0, 8.0, 26.0, 26.0));
    let x = anchor.x.min(ww - WIDTH - 8.0).max(8.0);
    let card = Rect::new(x.round(), (anchor.bottom() + 6.0).round(), WIDTH, height);
    menu_look::card(s, ui, card);
    s.hit_area(card, Target::NewTabCard, "");

    let machine = w.machines.get(&menu.machine).map(|m| m.name.clone()).unwrap_or_default();
    let inner = card.x + PAD;
    let room = WIDTH - 2.0 * PAD;
    let machine = Theirs::name(machine);
    let words = look.show(sidebar::new_tab_on(machine.clone())).to_uppercase();
    let spaced = room - 16.0 - 0.8 * words.text().chars().count() as f32;
    let header = fonts.fit_shown(Face::UiSemibold, small, words, spaced);
    menu_look::label(s, look, fonts, Rect::new(inner + 8.0, card.y + PAD, 0.0, HEADER), header);

    let mut y = card.y + PAD + HEADER;
    for (i, item) in items.iter().enumerate() {
        let row = Rect::new(inner, y, room, ROW);
        let target = Target::NewTabItem(i);
        let hovered = look.hover.as_ref() == Some(&target);
        menu_look::row(s, ui, row, Lit::of(i == menu.selected, hovered));
        let icon = Rect::new(row.x + 8.0, row.y + (ROW - 16.0) / 2.0, 16.0, 16.0);
        let (name, key) = match item {
            MenuItem::Terminal => {
                super::panebar::icons::terminal_icon(s, icon.x + 8.0, icon.y + 8.0, 15.0, ui.label);
                (look.show(sidebar::terminal()), w.keymap.label(Command::NewTab).unwrap_or_default())
            }
            MenuItem::Agent(e) => {
                super::scene::mark(s, fonts, look, &e.mark, icon);
                // Numbered 1–9; past the ninth, picked by the arrows only.
                (
                    look.show(Theirs::name(&e.name)),
                    if i <= crate::model::catalog::NUMBERED { i.to_string() } else { String::new() },
                )
            }
        };
        let kx = if key.is_empty() {
            row.right()
        } else {
            menu_look::keycap(s, look, fonts, Rect::new(row.right() - 7.0, row.y + ROW / 2.0, 0.0, 0.0), &key)
        };
        let colour = if i == menu.selected || hovered { ui.text } else { ui.secondary };
        let name = fonts.fit_shown(Face::UiMedium, base, name, (kx - 8.0 - icon.right() - 10.0).max(0.0));
        text(s, fonts, Face::UiMedium, base, icon.right() + 10.0, row.y, ROW, colour, name);
        s.hit_area(row, target, look.show(item.label()));
        y += ROW;
    }
    if note {
        let words = if looking { sidebar::looking_for_agents(machine) } else { sidebar::no_agents_found(machine) };
        let words = fonts.fit_shown(Face::Ui, small, look.show(words), room - 12.0);
        text(s, fonts, Face::Ui, small, inner + 6.0, y, ROW, ui.label, words);
    }
}
