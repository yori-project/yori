//! Tooltips: the label of what the pointer is over, drawn in a small box
//! beside it, for the things whose own drawing doesn't say it.

use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::model::layout::Rect;

/// Whether hovering `target` shows its label as a tooltip: every
/// icon-only button (client.md, "Icons"), and the rows whose text the
/// tooltip completes (a machine's, a rail's).
pub(super) fn has_tooltip(target: &Target) -> bool {
    if let Target::Shells(hit) = target {
        return shells_has_tooltip(*hit);
    }
    matches!(
        target,
        Target::Jump
            | Target::Settings
            | Target::NewTab
            | Target::PinTerminal { .. }
            | Target::PinUnpin { .. }
            | Target::PinAgent { .. }
            | Target::PinEditor { .. }
            | Target::GroupTerminal { .. }
            | Target::GroupEditor { .. }
            | Target::EntryPin { .. }
            | Target::EntryTerminal { .. }
            | Target::EntryCopy { .. }
            | Target::HiddenFiles(_)
            | Target::Folders(_)
            | Target::Split(_)
            | Target::Invite(_)
            | Target::ChatButton(_)
            | Target::Zoom(_)
            | Target::Find(_, super::terminal::find::FindHit::Case | super::terminal::find::FindHit::Regex)
            | Target::Find(_, super::terminal::find::FindHit::Previous | super::terminal::find::FindHit::Next)
            | Target::Find(_, super::terminal::find::FindHit::Close)
            | Target::ToTab(_)
            | Target::Close(_)
            | Target::Person(_)
            | Target::CloseTab(_)
            | Target::StopEcho(_)
            | Target::Star(_)
            | Target::Machine(_)
            | Target::RailMachine(_)
            | Target::MachineTerminal(_)
            | Target::MachineWorktrees(_)
            | Target::RailShared
            | Target::ToggleSidebar
            | Target::RailAgents
            | Target::AddMachine
            | Target::UpdatePill
            | Target::NotUpdated
            | Target::FooterNote
            | Target::GitMenu(crate::model::git_menu::Hit::Row { dimmed: true, .. })
            | Target::History(_, super::history::Hit::Resume { dimmed: true, .. })
            | Target::Changes(_, crate::model::changes::Hit::Actions(crate::model::git_actions::Hit::Menu))
            | Target::Changes(
                _,
                crate::model::changes::Hit::StageAll
                    | crate::model::changes::Hit::UnstageAll
                    | crate::model::changes::Hit::Discard(_)
                    | crate::model::changes::Hit::DiscardHunk(_),
            )
    )
}

fn shells_has_tooltip(hit: crate::model::shells::Hit) -> bool {
    use crate::model::shells::Hit;
    !matches!(hit, Hit::Body | Hit::Pick(_))
}

/// Whether hovering `at` shows a tooltip that has all of `cut`, words drawn
/// there and cut short.
pub(super) fn completes(s: &Scene, at: (f32, f32), cut: &str) -> bool {
    s.hit(at.0, at.1)
        .is_some_and(|hit| has_tooltip(&hit.target) && hit.label.text().contains(cut.trim_end_matches('…')))
}

/// Draw the tooltip of what the pointer is over, if it has one: under it,
/// or over it at the window's foot, kept inside the window.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts) {
    let Some(target) = &look.hover else { return };
    let icon_only = has_tooltip(target)
        || matches!(target, Target::Session { .. })
            && s.hits.iter().any(|h| &h.target == target && h.label.text().contains(" · "));
    let Some(hit) = s.hits.iter().find(|h| &h.target == target).cloned() else { return };
    if !icon_only || hit.label.text().is_empty() {
        return;
    }
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.0 / 13.0;
    let tw = fonts.measure(Face::Ui, size, hit.label.text());
    let (w, h) = (tw + 16.0, 24.0);
    let mut x = (hit.rect.x + hit.rect.w / 2.0 - w / 2.0).round();
    x = x.clamp(4.0, (s.size.0 - w - 4.0).max(4.0));
    let mut y = hit.rect.bottom() + 6.0;
    if y + h > s.size.1 - 4.0 {
        y = hit.rect.y - 6.0 - h;
    }
    let tip = Rect::new(x, y, w, h);
    s.boxed(tip, ui.selected, ui.button_border, 1.0, 5.0);
    s.items.push(Item::Text {
        x: x + 8.0,
        baseline: baseline(fonts, Face::Ui, size, y, h),
        face: Face::Ui,
        size,
        spacing: 0.0,
        colour: ui.text,
        text: hit.label,
    });
}
