//! A pin's row in the sidebar: its filled pushpin (a click unpins it),
//! its folder's name (a click on the row shows or hides its files), "missing"
//! when its daemon said the folder isn't there, and, hovered, its quick
//! actions: the editor, a new terminal tab and the favourite or most-used
//! agent.

use super::super::canvas::Canvas;
use super::super::scene::{Look, Scene, Target, baseline};
use super::super::text::Face;
use super::{Editing, code_icon, pin_icon, terminal_icon, text};
use crate::language::Message;
use crate::language::messages::files;
use crate::language::messages::{machines, words};
use crate::language::{Said, Theirs};
use crate::model::catalog::{Entry as CatalogEntry, Kind};
use crate::model::files::pin_name;
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::sidebar::CHILD;
use crate::model::workspace::{EditorState, Workspace};
use std::path::Path;
use yori_client::{GroupId, PinId, PinItem};

/// A quick action's button, and the gap between two.
const BUTTON: f32 = 22.0;
const BUTTON_GAP: f32 = 2.0;

/// The pin a row draws.
pub(in crate::ui) struct PinRow<'a> {
    /// Its machine.
    pub machine: &'a MachineId,
    /// The pin.
    pub pin: PinId,
    /// Its folder there.
    pub folder: &'a Path,
    /// Its group, if it's in one.
    pub group: Option<GroupId>,
    /// Its files are shown under it.
    pub open: bool,
}

/// One pin's row in `row`.
pub(super) fn pin_row(c: &mut Canvas, w: &Workspace, row: Rect, p: &PinRow, e: &Editing) {
    // In a group, its icon under the group's name.
    let x = row.x + if p.group.is_some() { CHILD } else { 0.0 };
    let r = Rect::new(x, row.y, row.right() - x, row.h);
    let t = Targets::of(p.machine, p.pin);
    let hovered = t.hovered(c.look);
    let lifted = e.dragging.is_some_and(|(d, _)| d == p.pin);
    let onto = e.dragging.is_some_and(|(d, over)| d != p.pin && over == Some(PinItem::Pin(p.pin)));
    let ui = c.ui();
    if hovered && !lifted {
        c.s.rect(r, ui.selected.with_alpha(0.8), super::super::row_look::RADIUS);
    }
    if onto {
        c.s.boxed(r, ui.selected.with_alpha(0.8), ui.accent, 1.0, super::super::row_look::RADIUS);
    }
    let alpha = if lifted { 0.5 } else { 1.0 };
    let unpin_rect = pushpin(c, r, &t, hovered, alpha);
    let buttons = Buttons::place(w, p.machine, r);
    // When not hovered, that it's missing (no count: its sessions are
    // under it); hovered, its quick actions.
    let end = if hovered {
        buttons.draw(c, &t);
        buttons.leftmost() - 4.0
    } else if w.files.missing.contains(&(p.machine.clone(), p.folder.to_path_buf())) {
        missing(c, r)
    } else {
        r.right() - 4.0
    };
    let name = pin_name(p.folder);
    let base = super::super::sidebar::text_size(c.look);
    let nx = r.x + 6.0 + 12.0 + 8.0;
    let shown = c.fonts.fit(Face::Ui, base, &name, (end - nx).max(0.0));
    let colour = if hovered { ui.text } else { ui.secondary };
    let b = baseline(c.fonts, Face::Ui, base, r.y, r.h);
    text(c.s, nx, b, Face::Ui, base, colour.with_alpha(alpha), c.look.show(Theirs::name(shown)));
    let on = w.machines.get(p.machine).map(|m| m.name.clone()).unwrap_or_default();
    c.s.hit_area(r, t.row.clone(), c.look.show(row_tip(&name, &on, p.open)));
    hits(
        c.s,
        w,
        PinHits {
            look: c.look,
            unpin: unpin_rect,
            targets: &t,
            buttons: &buttons,
            machine: p.machine,
            name: &name,
            on: &on,
        },
    );
}

/// The row's tooltip: what its click does to its files now.
fn row_tip(name: &str, on: &str, open: bool) -> Message {
    let (name, on) = (Theirs::name(name), Theirs::name(on));
    if open { files::pin_hides(name, on) } else { files::pin_shows(name, on) }
}

/// What each part of a pin's row is, when clicked.
struct Targets {
    row: Target,
    terminal: Target,
    agent: Target,
    editor: Target,
    unpin: Target,
}

impl Targets {
    fn of(machine: &MachineId, pin: PinId) -> Targets {
        Targets {
            row: Target::Pin { machine: machine.clone(), pin },
            terminal: Target::PinTerminal { machine: machine.clone(), pin },
            agent: Target::PinAgent { machine: machine.clone(), pin },
            editor: Target::PinEditor { machine: machine.clone(), pin },
            unpin: Target::PinUnpin { machine: machine.clone(), pin },
        }
    }

    /// The pointer is over the row or one of its buttons.
    fn hovered(&self, look: &Look) -> bool {
        [&self.row, &self.terminal, &self.agent, &self.editor, &self.unpin]
            .iter()
            .any(|t| look.hover.as_ref() == Some(*t))
    }
}

/// Its pushpin, filled: where it is, for its click.
fn pushpin(c: &mut Canvas, r: Rect, t: &Targets, hovered: bool, alpha: f32) -> Rect {
    let ui = c.ui();
    let unpin_rect = Rect::new(r.x + 1.0, r.y + (r.h - BUTTON) / 2.0, BUTTON, BUTTON);
    let over = c.look.hover.as_ref() == Some(&t.unpin);
    if over {
        c.s.rect(unpin_rect, ui.selected, 5.0);
    }
    let colour = if over {
        ui.text
    } else if hovered {
        ui.muted
    } else {
        ui.label
    };
    pin_icon(c.s, unpin_rect.x + 6.0, unpin_rect.y + 6.0, 10.0, true, colour.with_alpha(alpha));
    unpin_rect
}

/// "missing" at the row's end: where its name must end.
fn missing(c: &mut Canvas, r: Rect) -> f32 {
    let small = super::super::sidebar::text_size(c.look) * 11.0 / 13.0;
    let end = r.right() - 4.0;
    let meta = c.look.show(files::missing());
    let mw = c.fonts.measure(Face::Ui, small, meta.text());
    let b = baseline(c.fonts, Face::Ui, small, r.y, r.h);
    text(c.s, end - 2.0 - mw, b, Face::Ui, small, c.ui().needs_you_text, meta);
    end - mw - 10.0
}

/// Where a pin's quick actions go, right to left: the agent, the
/// terminal, the editor; one not installed isn't drawn.
struct Buttons<'w> {
    agent: Option<(Rect, &'w CatalogEntry)>,
    terminal: Rect,
    /// On another machine, over SSH: asking for its address while it
    /// has none, disabled while the editor can't take its port.
    editor: Option<(Rect, &'w CatalogEntry, EditorState)>,
}

impl<'w> Buttons<'w> {
    fn place(w: &'w Workspace, machine: &MachineId, r: Rect) -> Buttons<'w> {
        let y = r.y + (r.h - BUTTON) / 2.0;
        let end = r.right() - 4.0;
        let agent = w.pin_agent(machine).map(|a| (Rect::new(end - BUTTON, y, BUTTON, BUTTON), a));
        let after_agent = agent.map_or(end, |(a, _)| a.x - BUTTON_GAP);
        let terminal = Rect::new(after_agent - BUTTON, y, BUTTON, BUTTON);
        let editor = w
            .pin_editor(machine)
            .map(|(e, state)| (Rect::new(terminal.x - BUTTON_GAP - BUTTON, y, BUTTON, BUTTON), e, state));
        Buttons { agent, terminal, editor }
    }

    fn leftmost(&self) -> f32 {
        self.editor.as_ref().map_or(self.terminal.x, |(e, ..)| e.x)
    }

    /// The quick actions, the one under the pointer lit.
    fn draw(&self, c: &mut Canvas, t: &Targets) {
        let ui = c.ui();
        if c.look.hover.as_ref() == Some(&t.terminal) {
            c.s.rect(self.terminal, ui.selected, 5.0);
        }
        terminal_icon(c.s, self.terminal.x + 5.0, self.terminal.y + 5.0, 12.0, ui.secondary);
        if let Some((rect, entry)) = self.agent {
            mark_button(c, (rect, entry), &t.agent, false);
        }
        if let Some((rect, entry, state)) = &self.editor {
            mark_button(c, (*rect, entry), &t.editor, matches!(state, EditorState::CantTakePort));
        }
    }
}

/// A quick action showing its program's mark (an editor without one, the
/// code icon), dulled while `off`.
fn mark_button(c: &mut Canvas, (rect, entry): (Rect, &CatalogEntry), target: &Target, off: bool) {
    let ui = c.ui();
    if c.look.hover.as_ref() == Some(target) && !off {
        c.s.rect(rect, ui.selected, 5.0);
    }
    let icon = Rect::new(rect.x + 4.0, rect.y + 4.0, 14.0, 14.0);
    if entry.kind == Kind::Editor && entry.mark.icon.is_none() {
        let colour = if off { ui.label.with_alpha(0.5) } else { ui.secondary };
        code_icon(c.s, icon.x + 1.0, icon.y + 1.0, 12.0, colour);
    } else {
        let mark = if off { entry.mark.dulled() } else { entry.mark.clone() };
        super::super::scene::mark(c.s, c.fonts, c.look, &mark, icon);
    }
}

struct PinHits<'a, 'w> {
    look: &'a Look<'a>,
    unpin: Rect,
    targets: &'a Targets,
    buttons: &'a Buttons<'w>,
    machine: &'a MachineId,
    name: &'a str,
    on: &'a str,
}

/// The row's buttons' click areas and tooltips, over the row's: the
/// quick action's place takes its click whenever the row is hovered (the
/// pointer is there), drawn or not yet.
fn hits(s: &mut Scene, w: &Workspace, h: PinHits<'_, '_>) {
    let (t, b, name, on) = (h.targets, h.buttons, h.name, h.on);
    s.hit_area(
        b.terminal,
        t.terminal.clone(),
        h.look.show(files::new_terminal_in(Theirs::name(name), Theirs::name(on))),
    );
    if let Some((rect, e)) = b.agent {
        s.hit_area(rect, t.agent.clone(), h.look.show(w.pin_agent_button_tip(h.machine, e, name, on)));
    }
    if let Some((rect, e, state)) = &b.editor {
        let open = machines::open_in(Theirs::name(name), Theirs::name(&e.name));
        let label: Said = match state.why_not(&e.name, on) {
            Some(why) => words::because(open, why).into(),
            None => open.into(),
        };
        s.hit_area(*rect, t.editor.clone(), h.look.show(label));
    }
    s.hit_area(h.unpin, t.unpin.clone(), h.look.show(files::unpin_on(Theirs::name(name), Theirs::name(on))));
}
