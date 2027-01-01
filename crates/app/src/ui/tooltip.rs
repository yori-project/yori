//! Tooltips: the label of what the pointer is over, drawn in a small box
//! beside it, for the things whose own drawing doesn't say it.

use super::canvas::{Canvas, Type};
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::model::layout::Rect;

/// Between a tooltip and the window's edge.
const MARGIN: f32 = 4.0;
/// Between a tooltip's side and its words.
const PADDING: f32 = 8.0;
/// The height of one of its lines.
const LINE: f32 = 24.0;

/// Whether hovering `target` shows its label as a tooltip: every
/// icon-only button (client.md, "Icons"), and the rows whose text the
/// tooltip completes (a machine's, a rail's).
pub(super) fn has_tooltip(target: &Target) -> bool {
    match target {
        Target::Shells(hit) => return shells_has_tooltip(*hit),
        Target::Worktrees(_, hit) => return worktrees_has_tooltip(hit),
        Target::Changes(_, hit) => return changes_has_tooltip(hit),
        Target::QuickActionsSettings(hit) => return hit.has_tooltip(),
        Target::Browser(hit) => return browser_has_tooltip(*hit),
        _ => {}
    }
    matches!(
        target,
        Target::Jump
            | Target::Settings
            | Target::NewTab
            | Target::PinTerminal(..)
            | Target::PinUnpin { .. }
            | Target::PinAgent(..)
            | Target::PinEditor(..)
            | Target::QuickAction(..)
            | Target::QuickGroup(..)
            | Target::MoreActions(..)
            | Target::GroupTerminal(..)
            | Target::GroupEditor(..)
            | Target::EntryPin { .. }
            | Target::EntryTerminal { .. }
            | Target::EntryCopy { .. }
            | Target::HiddenFiles(_)
            | Target::Folders(_)
            | Target::Split(_)
            | Target::SplitBrowser(_)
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
            | Target::WindowButton(_)
            | Target::ToggleSidebar
            | Target::TurnFold(_)
            | Target::RailAgents
            | Target::AddMachine
            | Target::UpdatePill
            | Target::NotUpdated
            | Target::FooterNote
            | Target::GitMenu(crate::model::git_menu::Hit::Row { dimmed: true, .. })
            | Target::History(_, super::history::Hit::Resume { dimmed: true, .. })
    )
}

fn browser_has_tooltip(hit: crate::model::browser::Hit) -> bool {
    use crate::model::browser::Hit;
    matches!(
        hit,
        Hit::Back(_)
            | Hit::Forward(_)
            | Hit::Reload(_)
            | Hit::OpenExternal(_)
            | Hit::Close(_)
            | Hit::TabNew(_)
            | Hit::TabClose(_, _)
    )
}

fn changes_has_tooltip(hit: &crate::model::changes::Hit) -> bool {
    use crate::model::changes::Hit;
    matches!(
        hit,
        Hit::Actions(crate::model::git_actions::Hit::Menu)
            | Hit::StageAll
            | Hit::UnstageAll
            | Hit::Discard(_)
            | Hit::DiscardHunk(_)
    )
}

fn shells_has_tooltip(hit: crate::model::shells::Hit) -> bool {
    use crate::model::shells::Hit;
    !matches!(hit, Hit::Body | Hit::Pick(_))
}

/// Whether an open card has what `target`'s tooltip would say, or is where it
/// would be drawn.
fn is_suppressed(target: &Target, w: &crate::model::workspace::Workspace) -> bool {
    let group_open = matches!(
        target,
        Target::QuickGroup(id, at, _) if w.win().quick_group.as_ref().is_some_and(|g| g.id == *id && g.at == *at)
    );
    group_open || w.quick_actions.menu.is_some()
}

fn worktrees_has_tooltip(hit: &crate::model::worktrees::Hit) -> bool {
    use crate::model::worktrees::Hit;
    matches!(hit, Hit::Branch(_) | Hit::Repository(_) | Hit::Made(_) | Hit::LastCommit(_))
}

/// Whether `target` is a choice, or a reason, whose words are cut when they
/// are long: its tooltip shows only then.
fn is_choice(target: &Target) -> bool {
    use crate::model::quick_start::Hit;
    matches!(
        target,
        Target::Setting(..)
            | Target::QuickStart(Hit::Language(_))
            | Target::Setup(crate::model::setup::Hit::Problem(_))
    )
}

/// Whether words drawn in `at` are cut.
fn holds_cut_words(s: &Scene, at: Rect) -> bool {
    s.items
        .iter()
        .any(|item| matches!(item, Item::Text { x, baseline, text, .. } if text.is_cut() && at.contains(*x, *baseline)))
}

/// Whether hovering `at` shows a tooltip that has all of `cut`, words drawn
/// there and cut short.
pub(super) fn completes(s: &Scene, at: (f32, f32), cut: &str) -> bool {
    s.hit(at.0, at.1).is_some_and(|hit| {
        hit.target == Target::FooterNote
            || (has_tooltip(&hit.target) || is_choice(&hit.target))
                && cut.split('…').all(|left| hit.label.text().contains(left))
    })
}

/// Draw the tooltip of what the pointer is over, if it has one: under it,
/// or over it at the window's foot, kept inside the window.
pub(super) fn draw(s: &mut Scene, w: &crate::model::workspace::Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(target) = &look.hover else { return };
    if is_suppressed(target, w) {
        return;
    }
    let completes = has_tooltip(target)
        || matches!(target, Target::Session { .. })
            && s.hits.iter().any(|h| &h.target == target && h.label.text().contains(" · "));
    let Some(hit) = s.hits.iter().find(|h| &h.target == target).cloned() else { return };
    if !(completes || is_choice(target) && holds_cut_words(s, hit.rect)) || hit.label.text().is_empty() {
        return;
    }
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.0 / 13.0;
    let set = Type { face: Face::Ui, size, colour: ui.text };
    let mut c = Canvas { s, look, fonts };
    let most = (c.s.size.0 - 2.0 * (MARGIN + PADDING)).max(0.0);
    let lines = c.wrap(set, &hit.label, most);
    let widest = lines.iter().map(|line| c.measure(set, line.text())).fold(0.0, f32::max);
    let (w, h) = (widest + 2.0 * PADDING, LINE * lines.len() as f32);
    let mut x = (hit.rect.x + hit.rect.w / 2.0 - w / 2.0).round();
    x = x.clamp(MARGIN, (s.size.0 - w - MARGIN).max(MARGIN));
    let mut y = hit.rect.bottom() + 6.0;
    if y + h > s.size.1 - MARGIN {
        y = hit.rect.y - 6.0 - h;
    }
    s.boxed(Rect::new(x, y, w, h), ui.selected, ui.button_border, 1.0, 5.0);
    for (n, text) in lines.into_iter().enumerate() {
        s.items.push(Item::Text {
            x: x + PADDING,
            baseline: baseline(fonts, Face::Ui, size, y + LINE * n as f32, LINE),
            face: Face::Ui,
            size,
            spacing: 0.0,
            colour: ui.text,
            text,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::has_tooltip;
    use crate::model::layout::{PaneId, Rect};
    use crate::model::quick_actions::{Builtin, Placed};
    use crate::model::workspace::quick_actions::{MoreAnchor, PressedAt};
    use crate::ui::scene::Target;

    #[test]
    fn quick_action_targets_have_tooltips() {
        let pane = PaneId(1);
        let at = PressedAt::PaneBar(pane);
        let rect = Rect::new(10.0, 10.0, 26.0, 26.0);
        assert!(has_tooltip(&Target::QuickAction(
            Placed::Builtin(Builtin::Find),
            at.clone(),
            crate::model::workspace::quick_actions::QuickTarget::Fixed,
        )));
        assert!(has_tooltip(&Target::QuickGroup("agents".into(), at, rect)));
        assert!(has_tooltip(&Target::MoreActions(MoreAnchor::Pane(pane), rect)));
    }
}
