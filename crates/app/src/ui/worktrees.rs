//! Drawing a machine's worktrees tab from
//! `model::worktrees`: a pane card holding its title and the list of
//! worktrees, each a soft card under its repository's heading; once one is
//! shown, its file tree and the selected file beside it on soft cards; and
//! Clean up's dialog over them. Only what is in view is drawn.

mod batch;
mod card;
mod dialog;
mod files;
mod input;
mod list;
mod sidebar;
mod toolbar;

pub(super) use sidebar::icon as sidebar_icon;

use super::canvas::Canvas;
use super::scene::{Look, Scene, Target, over};
use super::text::Fonts;
use crate::model::layout::{PaneId, Rect};
use crate::model::workspace::Workspace;
use crate::model::worktrees::Hit;

/// A files card's heading, as the changes view's.
const HEAD: f32 = 34.0;
/// Everything above the list's rows, and the padding under them.
const LIST_HEAD: f32 = crate::model::worktrees::rows::LIST_HEAD;
const LIST_FOOT: f32 = 14.0;
/// The pane's padding either side, and between its cards.
const PAD: f32 = 20.0;
const GAP: f32 = 14.0;
/// A soft card's corners.
const CARD_RADIUS: f32 = 14.0;

/// Where a worktrees tab is drawn.
pub struct Place {
    /// Its pane.
    pub pane: PaneId,
    /// The pane's rectangle.
    pub rect: Rect,
    /// It has the focus.
    pub focused: bool,
}

/// What every part of the tab draws with, and the pane it draws.
struct Tab<'a, 'l> {
    c: Canvas<'a, 'l>,
    pane: PaneId,
}

impl Tab<'_, '_> {
    /// The target of `hit` in this tab.
    fn target(&self, hit: Hit) -> Target {
        Target::Worktrees(self.pane, hit)
    }

    /// Whether the pointer is over `hit`.
    fn hovered(&self, hit: &Hit) -> bool {
        matches!(&self.c.look.hover, Some(Target::Worktrees(pane, over)) if *pane == self.pane && over == hit)
    }

    /// The tab's pane card: its fill, and the focus ring while focused.
    fn pane_card(&mut self, rect: Rect, focused: bool) {
        let ui = self.c.ui();
        let border = if focused { over(ui.focus, ui.pane) } else { ui.border };
        self.c.s.boxed(rect, ui.pane, border, 1.0, self.c.look.theme.pane.radius);
    }

    /// A soft card on the pane, lighter as `lift` grows: 0 at rest.
    fn soft_card(&mut self, rect: Rect, lift: f32) {
        let ui = self.c.ui();
        self.c.s.rect(rect, over(ui.text.with_alpha(0.035 + lift), ui.pane), CARD_RADIUS);
    }
}

/// The list, and beside it the tree's and the file's cards once a
/// worktree is shown (`detail`), in `rect` with `gap` between cards.
fn columns(rect: Rect, gap: f32, detail: bool) -> (Rect, Option<(Rect, Rect)>) {
    if !detail {
        return (rect, None);
    }
    let list_w = (rect.w * 0.34).clamp(260.0, 440.0).min(rect.w * 0.45);
    let tree_w = (rect.w * 0.2).clamp(170.0, 300.0).min(rect.w * 0.25);
    let list = Rect::new(rect.x, rect.y, list_w, rect.h);
    let tree = Rect::new(list.right() + gap, rect.y, tree_w, rect.h);
    let file = Rect::new(tree.right() + gap, rect.y, (rect.right() - tree.right() - gap).max(0.0), rect.h);
    (list, Some((tree, file)))
}

/// Draw the worktrees tab at `place`.
pub fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, place: Place) {
    let Some(view) = w.worktrees.views.get(&place.pane) else { return };
    let mut tab = Tab { c: Canvas { s, look, fonts }, pane: place.pane };
    tab.pane_card(place.rect, place.focused);
    let inner = Rect::new(place.rect.x + PAD, place.rect.y, (place.rect.w - 2.0 * PAD).max(0.0), place.rect.h);
    list::heading(&mut tab, w, view, inner);
    toolbar::draw(&mut tab, w, view, inner);
    let body = Rect::new(inner.x, inner.y + LIST_HEAD - LIST_FOOT, inner.w, (inner.h - LIST_HEAD).max(0.0));
    let (list, beside) = columns(body, GAP, view.detail.is_some());
    tab.c.s.hit_area(list, Target::Worktrees(place.pane, Hit::List), "");
    list::draw(&mut tab, w, view, list);
    if let (Some(detail), Some((tree, file))) = (&view.detail, beside) {
        tab.soft_card(tree, 0.0);
        tab.soft_card(file, 0.0);
        files::tree(&mut tab, detail, tree);
        files::file(&mut tab, w, detail, file);
    }
    if let Some(clean_up) = &view.clean_up {
        dialog::draw(&mut tab, clean_up, place.rect);
    } else if let Some(review) = &view.batch.review {
        let next = w.worktrees.listings.get(&view.machine).and_then(|listing| view.batch.next_individual(listing));
        batch::draw(&mut tab, review, place.rect, &view.machine_name, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_the_tab_until_a_worktree_is_shown_then_three_cards_share_it() {
        let rect = Rect::new(300.0, 50.0, 1200.0, 700.0);
        assert_eq!(columns(rect, 6.0, false), (rect, None));
        let (list, Some((tree, file))) = columns(rect, 6.0, true) else { panic!() };
        assert_eq!((list.x, tree.x, file.x), (300.0, list.right() + 6.0, tree.right() + 6.0));
        assert_eq!(file.right(), rect.right());
        assert!(file.w > list.w && list.w > tree.w, "the file has the most room");
        // Narrow: nothing runs past the tab.
        let narrow = Rect::new(0.0, 0.0, 500.0, 400.0);
        let (_, Some((_, file))) = columns(narrow, 6.0, true) else { panic!() };
        assert!(file.w > 0.0 && file.right() <= narrow.right());
    }
}
