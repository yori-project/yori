//! One tab in the strip: its background, its icon (or whoever asks to
//! drive it, or the echo mark), its bell, its title and close button while
//! it's open, and what a click on each does.

use super::TabStrip;
use crate::language::messages::panes;
use crate::language::{Shown, Theirs};
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::{Rect, TabId};
use crate::model::theme::{Rgba, UiColours};
use crate::ui::chrome;
use crate::ui::scene::icons::{cog, mark, speaker};
use crate::ui::scene::item::Item;
use crate::ui::scene::target::Target;
use crate::ui::scene::{DIMMED, TAB_MARK, TAB_OPEN, baseline, clip, over, size};
use crate::ui::text::Face;

/// A tab where it is drawn.
pub(super) struct PlacedTab<'t> {
    /// Its group.
    pub(super) group: usize,
    pub(super) tab: TabId,
    pub(super) title: &'t Shown,
    pub(super) rect: Rect,
    /// Not scrolled out of the strip.
    pub(super) in_view: bool,
    /// Its place among the strip's tabs.
    pub(super) position: usize,
}

/// The colour of a tab's icon and title, and whether its marks are
/// dimmed.
#[derive(Clone, Copy)]
struct TabInk {
    colour: Rgba,
    faded: bool,
}

impl TabInk {
    /// `base`, dimmed if `faded`, and the same rule for the tab's other
    /// marks.
    fn new(base: Rgba, faded: bool) -> TabInk {
        let undimmed = TabInk { colour: base, faded };
        TabInk { colour: undimmed.dim(base), faded }
    }

    /// Shown from the launch cache, or its machine not answering:
    /// dimmed (the dots that said so are gone).
    fn dim(self, c: Rgba) -> Rgba {
        if self.faded { c.with_alpha(DIMMED) } else { c }
    }
}

impl TabStrip<'_, '_> {
    /// One tab, its hits clipped to `view`.
    pub(super) fn draw_tab(&mut self, placed: &PlacedTab, view: Rect) {
        let (look, w) = (self.look, self.w);
        let ui = &look.theme.ui;
        let tab = placed.tab;
        let is_shown = self.shown == Some(tab);
        let lifted = self.lifted_tab == Some(tab);
        self.draw_tab_background(placed.rect, tab);
        let g = &self.groups[placed.group];
        let faded = g.dimmed || g.dulled;
        // Every tab's icon and title at full strength (the owner,
        // 2026-11-12: brighter, not faded); the selected one shows
        // by its background.
        let ink = TabInk::new(if is_shown { ui.current_text } else { ui.text }, faded);
        // The icon, 12 px, 10 px in: the program's mark, else `>_`; a
        // settings or file tab its own.
        let icon = Rect::new(placed.rect.x + 10.0, placed.rect.y + 7.0, TAB_MARK, TAB_MARK);
        // The echo mark, where the icon's place is
        // free for it: someone asking to drive keeps theirs.
        let reading = w.tab_echo(tab) && w.tab_asker(tab).is_none();
        self.draw_tab_icon(tab, icon, ink, reading);
        // The bell mark (or dirty indicator on an unsaved file editor tab):
        // a 5 px accent dot on the icon's top-right corner.
        let dirty_viewer = w.layout.tab(tab).and_then(|t| w.viewers.get(&t.focus)).is_some_and(|v| v.is_dirty());
        if w.tab_bell(tab) || dirty_viewer {
            let (dx, dy) = (icon.right() - 1.5, icon.y + 1.5);
            self.s.rect(Rect::new(dx - 3.5, dy - 3.5, 7.0, 7.0), bell_ring(ui, lifted, is_shown), 3.5);
            self.s.rect(Rect::new(dx - 2.5, dy - 2.5, 5.0, 5.0), ui.accent, 2.5);
        }
        self.tab_hits(placed, view, icon, reading);
        if self.open(tab) {
            self.draw_title_and_close(placed, ink, view);
        }
    }

    /// Dragged, lifted on the selected fill; else shown or hovered, filled.
    fn draw_tab_background(&mut self, rect: Rect, tab: TabId) {
        let ui = &self.look.theme.ui;
        let is_shown = self.shown == Some(tab);
        let lifted = self.lifted_tab == Some(tab);
        let radius = chrome::strip_radius(self.look.theme);
        let hovered = self.hovered_tab == Some(tab);
        if lifted {
            // Dragged: lifted on the selected
            // fill, its border the focus ring's at 60% so it reads as
            // held.
            self.s.lifted = Some(rect);
            self.s.boxed(rect, ui.selected, over(ui.focus.with_alpha(0.6), ui.window), 1.0, radius);
        } else if is_shown || hovered {
            self.s.rect(rect, if is_shown { ui.current } else { ui.selected.with_alpha(0.6) }, radius);
        }
    }

    /// The tab's icon in `icon`: whoever asks to drive it, the echo mark
    /// while `reading`, a view's own icon, the program's mark, else `>_`.
    fn draw_tab_icon(&mut self, tab: TabId, icon: Rect, ink: TabInk, reading: bool) {
        let (look, w) = (self.look, self.w);
        let (ui, colour) = (&look.theme.ui, ink.colour);
        let tab_of = w.layout.tab(tab);
        let (cx, cy) = (icon.x + TAB_MARK / 2.0, icon.y + TAB_MARK / 2.0);
        let s = &mut *self.s;
        if let Some(a) = w.tab_asker(tab) {
            self.draw_asker(&a.initials, a.colour, icon);
        } else if reading {
            // The echo mark: a speaker in the
            // icon's place while the voice reads from this tab.
            speaker(s, icon.x, icon.y, TAB_MARK, ink.dim(ui.accent));
        } else if tab_of.is_some_and(|t| w.settings_tab == Some(t.focus)) {
            cog(s, cx, cy, 11.0, colour);
        } else if tab_of.is_some_and(|t| w.is_agents_view(t.focus)) {
            // The Agents view's: the agents section's two eyes.
            crate::ui::sidebar::agents_icon(s, icon.x - 1.0, icon.y - 1.0, TAB_MARK + 2.0, colour);
        } else if tab_of.is_some_and(|t| w.history.contains_key(&t.focus)) {
            crate::ui::history::clock_icon(s, cx, cy, TAB_MARK, colour);
        } else if tab_of.is_some_and(|t| w.worktrees.views.contains_key(&t.focus)) {
            crate::ui::changes::branch_icon(s, cx, cy, TAB_MARK, colour);
        } else if tab_of.is_some_and(|t| w.viewers.contains_key(&t.focus)) {
            crate::ui::files::file_icon(s, icon.x - 0.5, icon.y - 0.5, 13.0, colour);
        } else if let Some((_, mut mark)) = w.tab_mark(tab) {
            // The program's mark, as its pane bar's but not dulled.
            mark.background = ink.dim(mark.background);
            mark.foreground = ink.dim(mark.foreground);
            self::mark(s, self.fonts, look, &mark, icon);
        } else {
            crate::ui::files::terminal_icon(s, icon.x, icon.y, TAB_MARK, colour);
        }
    }

    /// Someone asks to drive a pane of it: their
    /// avatar in its place, in their colour.
    fn draw_asker(&mut self, initials: &str, member: usize, icon: Rect) {
        let theme = self.look.theme;
        let m = theme.members[member.min(theme.members.len() - 1)];
        self.s.rect(icon, m.colour, TAB_MARK / 2.0);
        let tiny = self.look.ui_size * 7.0 / 13.0;
        let lw = self.fonts.measure(Face::UiSemibold, tiny, initials);
        self.s.items.push(Item::Text {
            x: (icon.x + (TAB_MARK - lw) / 2.0).round(),
            baseline: baseline(self.fonts, Face::UiSemibold, tiny, icon.y, icon.h),
            face: Face::UiSemibold,
            size: tiny,
            spacing: 0.0,
            colour: theme.initials(member),
            text: self.look.show(Theirs::initials(initials)),
        });
    }

    /// Where a click shows the tab, and where one on the echo mark stops
    /// the voice.
    fn tab_hits(&mut self, placed: &PlacedTab, view: Rect, icon: Rect, reading: bool) {
        let tab = placed.tab;
        if self.lifted_tab != Some(tab) {
            self.s.tabs.push((tab, placed.rect, placed.in_view));
        }
        if let Some(hit) = clip(placed.rect, view) {
            self.s.hit_area(hit, Target::Tab(tab, placed.position), placed.title.clone());
        }
        // A click on the echo mark stops the voice and doesn't
        // show the tab: its hit is over the tab's.
        if reading && let Some(hit) = clip(Rect::new(icon.x - 3.0, icon.y - 3.0, TAB_MARK + 6.0, TAB_MARK + 6.0), view)
        {
            self.s.hit_area(hit, Target::StopEcho(tab), self.look.show(panes::stop_echo()));
        }
    }

    /// An open tab's title, and its x.
    fn draw_title_and_close(&mut self, placed: &PlacedTab, ink: TabInk, view: Rect) {
        let ui = &self.look.theme.ui;
        let (tab, title, rect) = (placed.tab, placed.title, placed.rect);
        // Half a pixel to spare: a title at its natural width fits whole.
        let left = 10.0 + TAB_MARK + 6.0;
        let fitted = self.fonts.fit_shown(Face::Ui, self.base, title.clone(), (rect.w - TAB_OPEN + 0.5).max(0.0));
        self.s.items.push(Item::Text {
            x: rect.x + left,
            baseline: baseline(self.fonts, Face::Ui, self.base, rect.y, size::TAB),
            face: Face::Ui,
            size: self.base,
            spacing: 0.0,
            colour: ink.colour,
            text: fitted,
        });
        // Its x, 16 px, 5 px from the end: closes the tab as ⌘W
        // closes each of its panes.
        let close = Rect::new(rect.right() - 5.0 - 16.0, rect.y + 5.0, 16.0, 16.0);
        let target = Target::CloseTab(tab);
        let on = self.look.hover.as_ref() == Some(&target);
        if on {
            self.s.rect(close, ui.tab_divider, 4.0);
        }
        let (cx, cy, d) = (close.x + 8.0, close.y + 8.0, 3.5);
        let c = if on { ui.text } else { ink.dim(ui.label) };
        self.s.line((cx - d, cy - d), (cx + d, cy + d), crate::ui::files::STROKE, c);
        self.s.line((cx + d, cy - d), (cx - d, cy + d), crate::ui::files::STROKE, c);
        let panes = self.w.layout.tab(tab).map(|t| t.root.panes().len()).unwrap_or(1);
        let keys = self.w.keymap.label(Command::ClosePane).filter(|_| panes == 1);
        if let Some(hit) = clip(close, view) {
            let close = panes::close_tab(self.w.tab_title(tab));
            self.s.hit_area(hit, target, self.look.show(with_keys(close, keys)));
        }
    }
}

/// The ring round a tab's bell mark: the colour under it, the lifted
/// fill, the current tab's or the strip's own.
fn bell_ring(ui: &UiColours, lifted: bool, shown: bool) -> Rgba {
    match (lifted, shown) {
        (true, _) => ui.selected,
        (false, true) => ui.current,
        (false, false) => ui.window,
    }
}
