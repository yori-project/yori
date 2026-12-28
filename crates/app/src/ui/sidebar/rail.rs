//! The collapsed sidebar: the rail's 44 px of icons, a chip per machine,
//! the people and the agents. Its own module as the other way the
//! sidebar is drawn.

use super::icons::{agents_icon, device, machine_icon, plus, star, state_colour};
use super::{RAIL, text, text_size};
use crate::language::Theirs;
use crate::language::messages::{sidebar, words};
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::Rect;
use crate::model::sidebar::Section;
use crate::model::sidebar::{self as rows};
use crate::model::sidebar_top;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::row_look;
use crate::ui::scene::{Look, Scene, Target, baseline, cog};
use crate::ui::text::{Face, Fonts};

/// The rail (no board: its look is put to the owner): from level
/// with the panes' top, below macOS's window buttons (no logo; Jump anywhere at
/// the tab strip's end since 2026-11-12), each machine as its state dot over
/// its first two letters (this machine its dot alone; the starred one marked),
/// "Shared with you" and Agents with their counts, and at the foot settings and
/// "+ Add machine". Each has its tooltip: a machine's is its name, then its
/// row's.
pub(crate) fn rail(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let base = text_size(look);
    let small = base * 11.0 / 13.0;
    // Floating, everything moves with the card (`chrome::rail_shift`).
    let shift = crate::ui::chrome::rail_shift(look.theme);
    let cx = shift + RAIL / 2.0;
    // Its machines under the logo, as the full sidebar's rows; Jump
    // anywhere is at the tab strip's end (the owner, 2026-11-12).
    crate::ui::logo::rail(s, w, look, fonts);
    let foot =
        crate::ui::chrome::sidebar_card(w, look.theme).map_or(w.win().window.1 - 10.0, |c| c.bottom()) - RAIL_CHIP;
    let mut y = sidebar_top::rows_top(w);
    let item = RAIL_CHIP + 4.0;
    // Room for the machines, then "Shared with you" and Agents above the foot.
    let shared: usize = w.machines.shared().map(|m| m.shared_sessions().len()).sum();
    let listed = rows::agents(w);
    let agents = listed.len();
    // The count turns the needs-you red while any agent needs you.
    let needing = crate::model::agent_list::needing_you(&listed);
    let sections = usize::from(shared > 0) + usize::from(agents > 0);
    let machines_end = foot - item - 8.0 - sections as f32 * item;
    for m in w.machines.visible_owned() {
        if y + item > machines_end {
            break;
        }
        draw_rail_machine(
            s,
            w,
            look,
            fonts,
            RailRow { m, r: Rect::new(shift + 4.0, y, RAIL - 8.0, RAIL_CHIP), cx, small },
        );
        y += item;
    }
    let mut y = machines_end + 4.0;
    for (n, target, section) in
        [(shared, Target::RailShared, Section::Shared), (agents, Target::RailAgents, Section::Agents)]
    {
        if n == 0 {
            continue;
        }
        let r = Rect::new(shift + 4.0, y, RAIL - 8.0, RAIL_CHIP);
        rail_chip(s, look, r, look.hover.as_ref() == Some(&target));
        if target == Target::RailShared {
            people(s, cx - 7.0, r.y + 2.0, 14.0, ui.label);
        } else {
            agents_icon(s, cx - 7.0, r.y + 2.0, 14.0, ui.label);
        }
        let count = look.show(Theirs::number(n));
        let cw = fonts.measure(Face::Ui, small, count.text());
        let red = target == Target::RailAgents && needing > 0;
        text(
            s,
            (cx - cw / 2.0).round(),
            baseline(fonts, Face::Ui, small, r.y + 18.0, 14.0),
            Face::Ui,
            small,
            if red { ui.needs_you_text } else { ui.label },
            count,
        );
        let label = words::joined(section.label(), Theirs::number(n));
        let label = if red { words::listed(label, sidebar::need_you(needing as u64)) } else { label };
        s.hit_area(r, target, look.show(label));
        y += item;
    }
    // The foot: "+ Add machine" over settings.
    let add = Rect::new(shift + 4.0, foot - item, RAIL - 8.0, RAIL_CHIP);
    rail_chip(s, look, add, look.hover == Some(Target::AddMachine));
    plus(s, cx, add.y + RAIL_CHIP / 2.0, 15.0, ui.label);
    s.hit_area(add, Target::AddMachine, look.show(Command::ConnectMachine.title()));
    let gear = Rect::new(shift + 4.0, foot, RAIL - 8.0, RAIL_CHIP);
    rail_chip(s, look, gear, look.hover == Some(Target::Settings));
    cog(s, cx, gear.y + RAIL_CHIP / 2.0, 15.0, ui.label);
    crate::ui::update_pill::rail_dot(s, w, look, gear);
    let settings = with_keys(Command::Settings.title(), w.keymap.label(Command::Settings));
    s.hit_area(gear, Target::Settings, look.show(settings));
}

struct RailRow<'a> {
    m: &'a crate::model::machines::MachineView,
    r: Rect,
    cx: f32,
    small: f32,
}

fn draw_rail_machine(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, row: RailRow<'_>) {
    let ui = &look.theme.ui;
    let RailRow { m, r, cx, small } = row;
    let target = Target::RailMachine(m.id.clone());
    rail_chip(s, look, r, look.hover.as_ref() == Some(&target));
    let local = m.kind == crate::model::machines::Kind::Local;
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

/// A rail icon's chip: as wide as the rail's 4 px in from each side, and
/// square; the logo's mark is one too (`logo::rail`).
pub(crate) const RAIL_CHIP: f32 = RAIL - 8.0;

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
