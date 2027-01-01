//! The floating interactive quick start guide anchored beside the sidebar:
//! highlights the live control for the current step and renders a compact
//! non-blocking card pointing to it.

mod language_line;
mod steps;

use super::App;
use super::canvas::Canvas;
use super::scene::{Look, Scene, Target};
use super::text::Fonts;
use crate::model::blocks::{Place, Side};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Panel, Placed, Surface};
use crate::model::quick_start::{Hit, QuickStart, Step};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{ActionRow, MoreAnchor, PressedAt};

/// The floating card's width.
const WIDTH: f32 = 336.0;
/// Inner padding around the card's content.
const PAD: f32 = 16.0;
/// Gap between the sidebar edge and the card, and from the window edges.
const GAP: f32 = 14.0;
/// Half-height and width of the pointer arrow on the card's left edge.
const ARROW: f32 = 7.0;

/// Draw the quick start spotlight and floating card if open and no modal
/// dialog covers it.
pub(super) fn draw(s: &mut Scene, w: &Workspace, guide: &QuickStart, look: &Look, fonts: &mut Fonts) {
    let anchor = anchor_rect(s, w, guide.step);
    if let Some(rect) = anchor {
        highlight_anchor(s, look, rect);
    }
    let (sw, sh) = s.size;
    let width = (sw - 32.0).clamp(240.0, WIDTH);
    let beside = match s.places.sidebar().and_then(Place::edge) {
        Some((Side::Left, slot)) => slot.x - GAP - width,
        Some((_, slot)) => slot.right() + GAP,
        None => GAP,
    };
    let x = beside.min((sw - width - GAP).max(GAP)).round();

    let mut body = Scene { size: s.size, ..Scene::default() };
    let mut c = Canvas { s: &mut body, look, fonts };
    let height = steps::draw_body(&mut c, w, guide, Rect::new(x, 0.0, width, 0.0));
    let ideal_y = anchor.map_or(sh * 0.2, |a| a.y + a.h / 2.0 - height * 0.45);
    let y = ideal_y.clamp(GAP, (sh - height - GAP).max(GAP)).round();
    super::share::shift::shift(&mut body, y);

    let ui = &look.theme.ui;
    let card = Rect::new(x, y, width, height);
    s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 12.0);
    s.unnamed_area(card, Target::QuickStart(Hit::Card));
    if let Some(a) = anchor {
        draw_pointer(s, ui, card, a);
    }
    s.items.append(&mut body.items);
    s.hits.append(&mut body.hits);
}

/// Find the live sidebar control rect to highlight and anchor against.
fn anchor_rect(s: &Scene, w: &Workspace, step: Step) -> Option<Rect> {
    let local = w.machines.local_id();
    match step {
        Step::Connect => find_hit(s, |t| matches!(t, Target::AddMachine)),
        Step::Folders => machine_folders_hit(s, local).or_else(|| machine_hit(s, local)),
        Step::Pins => pins_anchor(s, local),
        Step::Groups => groups_anchor(s, local),
        Step::QuickActions => machine_actions_anchor(s, local).or_else(|| machine_hit(s, local)),
        Step::QuickAgent => first_pin_hit(s, local).or_else(|| machine_hit(s, local)),
    }
}

fn find_hit(s: &Scene, pred: impl Fn(&Target) -> bool) -> Option<Rect> {
    s.hits.iter().find(|h| h.rect.w > 0.0 && h.rect.h > 0.0 && pred(&h.target)).map(|h| h.rect)
}

fn machine_hit(s: &Scene, local: &MachineId) -> Option<Rect> {
    find_hit(s, |t| matches!(t, Target::Machine(m) if m == local))
}

fn machine_folders_hit(s: &Scene, local: &MachineId) -> Option<Rect> {
    find_hit(s, |t| match t {
        Target::Folders(m) => m == local,
        Target::QuickAction(Placed::Panel(Panel::Folders), PressedAt::Row(ActionRow::Machine { machine }), _) => {
            machine == local
        }
        _ => false,
    })
}

fn machine_actions_anchor(s: &Scene, local: &MachineId) -> Option<Rect> {
    let mut bounds: Option<Rect> = None;
    for hit in &s.hits {
        if hit.rect.w <= 0.0 || hit.rect.h <= 0.0 || !is_machine_action(&hit.target, local) {
            continue;
        }
        bounds = Some(match bounds {
            None => hit.rect,
            Some(prev) => union_rect(prev, hit.rect),
        });
    }
    bounds
}

fn is_machine_action(target: &Target, local: &MachineId) -> bool {
    match target {
        Target::QuickAction(_, PressedAt::Row(ActionRow::Machine { machine }), _)
        | Target::QuickGroup(_, PressedAt::Row(ActionRow::Machine { machine }), _)
        | Target::MoreActions(MoreAnchor::Row(ActionRow::Machine { machine }), _) => machine == local,
        _ => false,
    }
}

fn union_rect(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    let right = a.right().max(b.right());
    let bottom = a.bottom().max(b.bottom());
    Rect::new(x, y, right - x, bottom - y)
}

fn first_pin_hit(s: &Scene, local: &MachineId) -> Option<Rect> {
    find_hit(s, |t| matches!(t, Target::Pin { machine, .. } if machine == local))
}

fn pins_anchor(s: &Scene, local: &MachineId) -> Option<Rect> {
    first_pin_hit(s, local)
        .or_else(|| find_hit(s, |t| matches!(t, Target::Entry { at, folder: true } if &at.machine == local)))
        .or_else(|| machine_folders_hit(s, local))
        .or_else(|| machine_hit(s, local))
}

fn groups_anchor(s: &Scene, local: &MachineId) -> Option<Rect> {
    find_hit(s, |t| matches!(t, Target::Group { machine, .. } if machine == local))
        .or_else(|| first_pin_hit(s, local))
        .or_else(|| machine_hit(s, local))
}

/// Draw a subtle accent ring around the live sidebar control.
fn highlight_anchor(s: &mut Scene, look: &Look, anchor: Rect) {
    let accent = look.theme.ui.accent;
    let ring = Rect::new(anchor.x - 2.0, anchor.y - 2.0, anchor.w + 4.0, anchor.h + 4.0);
    s.boxed(ring, accent.with_alpha(0.10), accent, 2.0, 7.0);
}

/// Draw a small triangle on the left edge of `card` pointing at `anchor`.
fn draw_pointer(s: &mut Scene, ui: &crate::model::theme::UiColours, card: Rect, anchor: Rect) {
    if card.x < anchor.right() {
        return;
    }
    let cy = (anchor.y + anchor.h / 2.0).clamp(card.y + 18.0, card.bottom() - 18.0);
    let tip = (card.x - ARROW, cy);
    let top = (card.x + 1.0, cy - ARROW);
    let bot = (card.x + 1.0, cy + ARROW);
    s.triangle([tip, top, bot], ui.dialog);
    s.line(tip, top, 1.0, ui.dialog_border);
    s.line(tip, bot, 1.0, ui.dialog_border);
}

impl App {
    /// Handle a click on the floating quick start guide card.
    pub(super) fn quick_start_click(&mut self, hit: Hit) {
        match hit {
            Hit::Card => {}
            Hit::Close | Hit::Skip | Hit::Done => self.workspace.close_quick_start(),
            Hit::Back => self.workspace.quick_start_prev(),
            Hit::Next => self.workspace.quick_start_next(),
            Hit::Language(tag) => {
                let _ = self.save_setting("language", toml::Value::String(tag.to_string()));
            }
            Hit::OpenConnect => {
                let _ = self.run_command(Command::ConnectMachine, &[]);
            }
            Hit::ShowFolders => self.workspace.quick_start_show_folders(),
            Hit::OpenQuickActions => self.workspace.open_quick_actions_settings(Surface::Machine),
            Hit::SelectAgent(id) => self.workspace.quick_start_select_agent(id),
            Hit::StartAgent => self.finish_quick_start_agent(),
        }
        self.redraw();
    }

    fn finish_quick_start_agent(&mut self) {
        match self.workspace.finish_quick_start_agent() {
            Ok(id) => {
                let _ = self.save_setting("agent", toml::Value::String(id));
            }
            Err(why) => self.workspace.say(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::catalog::Installed;
    use crate::model::keymap::{Keymap, Platform};
    use crate::model::quick_start::{Hit, Step};
    use crate::model::theme::Theme;
    use crate::model::workspace::Workspace;
    use crate::ui::scene::{Look, Target, build};
    use crate::ui::terminal::Terminals;
    use crate::ui::text::Fonts;
    use std::path::PathBuf;
    use yori_client::{Pin, PinId, Pinned, Pins};

    #[test]
    fn quick_start_renders_every_step_and_hides_behind_modals() {
        let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
        let local = w.machines.local_id().clone();
        w.on_connected();
        let api_id = PinId::fresh();
        w.on_machine_pins(
            &local,
            Some(Pins {
                pinned: vec![Pinned::Pin(Pin { id: api_id, folder: PathBuf::from("/home/me/api") })],
                read_only: None,
                kept_unseen: 0,
            }),
        );
        let mut installed = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
        installed.paths.insert("claude".into(), "/usr/bin/claude".into());
        installed.paths.insert("codex".into(), "/usr/bin/codex".into());
        w.on_looked(&local, Ok(installed));

        let theme = Theme::dark();
        let terminals = Terminals::default();
        let mut fonts = Fonts::bundled();
        let look = Look {
            languages: &crate::language::Languages::default(),
            theme: &theme,
            dressed: None,
            mono_size: 13.0,
            ui_size: 13.0,
            cell: (8.0, 20.0),
            platform: Platform::Mac,
            focused: true,
            hover: None,
            hover_in: None,
            pointer: (-1.0, -1.0),
            terminals: &terminals,
            blink_on: true,
            dragging: None,
            form: None,
            files: Default::default(),
            find: None,
            link: None,
        };

        for step in Step::ALL {
            w.win_mut().quick_start.as_mut().unwrap().step = step;
            let scene = build(&w, &look, &mut fonts);
            assert!(
                scene.hits.iter().any(|h| matches!(h.target, Target::QuickStart(Hit::Card))),
                "step {} draws card",
                step.id()
            );
            // Sidebar remains clickable (no full-screen scrim hit over the window).
            assert!(
                !scene.hits.iter().any(|h| matches!(h.target, Target::QuickStart(_)) && h.rect.w >= 1400.0),
                "step {} stays non-blocking",
                step.id()
            );
        }

        // Opening the preferred agent picker hides the floating quick start card behind the modal.
        w.open_agent_picker(&local, std::path::PathBuf::from("/home/me/api")).unwrap();
        let scene = build(&w, &look, &mut fonts);
        assert!(scene.hits.iter().any(|h| matches!(h.target, Target::AgentPicker(_))));
        assert!(!scene.hits.iter().any(|h| matches!(h.target, Target::QuickStart(_))));
    }
}
