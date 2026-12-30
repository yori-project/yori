//! The tab strip: each group's label and tabs, their marks and
//! bells, dividers and where a lifted tab would land, scrolled to keep the
//! current tab in view. Its own module as the strip, apart from the panes.

mod ends;
mod lifting;
mod ordered;
mod tab;

use super::item::Item;
use super::strip_drag::StripDrag;
use super::target::Target;
use super::{DIMMED, Look, Scene, baseline, clip, over, size};
use crate::language::{Said, Shown};
use crate::model::blocks::Block;
use crate::model::commands::Command;
use crate::model::layout::{Rect, TabId};
use crate::model::strip;
use crate::model::theme::Rgba;
use crate::model::workspace::{Group, Workspace};
use crate::ui::chrome;
use crate::ui::mic_pill::{self, MicPillPlan};
use crate::ui::text::{Face, Fonts};
use crate::ui::top_bar_actions::{self, StripBudget, TopBarPlan};
use tab::PlacedTab;

pub(super) fn tab_strip(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some((place, spot)) = s.places.open(Block::Tabs).next() else { return };
    let band = spot.content;
    let order = place.draws.pieces.clone();
    // Floating, the strip's card goes under its tabs once they're placed.
    let card_under = s.items.len();
    let mut strip = TabStrip::new(s, fonts, w, look, band);
    if let Some(order) = order {
        strip.draw_ordered(&order, card_under);
    } else {
        strip.s.strip_row = Some(strip.strip);
        let (pieces, lift) = strip.natural_pieces();
        let (jump, top_bar, mic_pill) = strip.jump_and_top_bar(&pieces);
        let laid = strip.paint_tabs(pieces, lift, jump.room);
        strip.draw_end(&laid, card_under, ends::StripEnds { jump: &jump, top_bar: &top_bar, mic: &mic_pill });
    }
    if look.dressed.is_some() {
        s.read_area(band, look.theme.ui.text, None);
    }
}

/// What each of the tab strip's pieces is.
enum What {
    Label(usize, Shown, Shown),
    Divider,
    Tab(usize, TabId, Shown),
    /// Where what's lifted would land.
    Gap,
}

/// The strip's pieces in order: each one's widths, and what it is.
#[derive(Default)]
struct Pieces {
    sizes: Vec<strip::Piece>,
    what: Vec<What>,
}

impl Pieces {
    fn push(&mut self, size: strip::Piece, what: What) {
        self.sizes.push(size);
        self.what.push(what);
    }

    fn insert(&mut self, index: usize, size: strip::Piece, what: What) {
        self.sizes.insert(index, size);
        self.what.insert(index, what);
    }
}

/// The strip being drawn into the scene, and what each of its steps reads.
struct TabStrip<'a, 'l> {
    s: &'a mut Scene,
    fonts: &'a mut Fonts,
    w: &'a Workspace,
    look: &'a Look<'l>,
    /// The band the strip is in, and the strip's own row in it.
    band: Rect,
    strip: Rect,
    /// The top of the tabs in the strip.
    ty: f32,
    /// The tabs' text size, and the labels'.
    base: f32,
    small: f32,
    /// The tab shown in the window.
    shown: Option<TabId>,
    groups: Vec<Group>,
    names: Vec<Option<Said>>,
    /// The tab under the pointer, while nothing is dragged.
    hovered_tab: Option<TabId>,
    /// The tab being dragged.
    lifted_tab: Option<TabId>,
}

/// Jump anywhere's box at the strip's right end, and the room it leaves
/// the tabs.
struct JumpBox {
    label: String,
    /// Its width with its words.
    full: f32,
    width: f32,
    room: f32,
}

/// Where the strip's pieces are drawn.
struct Laid {
    placed: strip::Placed,
    /// The part of the strip the tabs scroll in.
    view: Rect,
    room: f32,
    /// The group being dragged.
    dragged_group: Option<usize>,
    /// The border of what's dragged.
    lifted_border: Rgba,
    /// A lifted tab's left edge and width, drawn last, over the rest.
    lifted_at: Option<(f32, f32)>,
}

impl<'a, 'l> TabStrip<'a, 'l> {
    fn new(s: &'a mut Scene, fonts: &'a mut Fonts, w: &'a Workspace, look: &'a Look<'l>, band: Rect) -> Self {
        let strip = chrome::tab_row(band, look.theme);
        let (groups, names) = chrome::named_groups(w);
        // The hovered tab (or the one being dragged) shows its title and
        // its x.
        let hovered_tab = match &look.hover {
            Some(Target::Tab(t, _) | Target::CloseTab(t)) if look.dragging.is_none() => Some(*t),
            _ => None,
        };
        TabStrip {
            s,
            fonts,
            w,
            look,
            band,
            strip,
            ty: strip.y + (size::TAB_STRIP - size::TAB) / 2.0,
            base: look.ui_size,
            small: look.ui_size * 11.0 / 13.0,
            shown: w.layout.active().map(|t| t.id),
            groups,
            names,
            hovered_tab,
            lifted_tab: look.dragging.and_then(|d| d.tab()),
        }
    }

    /// Whether `tab` shows its title: hovered or dragged.
    fn open(&self, tab: TabId) -> bool {
        self.hovered_tab == Some(tab) || self.lifted_tab == Some(tab)
    }

    fn paint_tabs(&mut self, mut pieces: Pieces, mut lift: Option<lifting::Lift>, room: f32) -> Laid {
        if let Some(foreign) = self.foreign_tab_lift() {
            lift = Some(foreign);
        }
        if let Some(pane) = self.pane_lift() {
            lift = Some(pane);
        }
        if let Some(lift) = &lift {
            self.make_way(&mut pieces, lift, room);
        }
        self.make_way_for_group(&mut pieces, room);
        let mut laid = self.lay_out(&pieces, room);
        self.s.items.push(Item::Clip(Some(laid.view)));
        self.draw_group_backdrops(&pieces, &laid);
        laid.lifted_at = self.lift_over(&mut pieces, &laid, lift);
        self.draw_pieces(&pieces, &laid);
        self.draw_fades(&laid);
        self.s.items.push(Item::Clip(None));
        laid
    }

    fn jump_label(&mut self) -> (String, f32) {
        let label = self.w.keymap.label(Command::Jump).unwrap_or_default();
        let jump_text = self.base * 12.0 / 13.0;
        let full = 8.0 + 13.0 + 6.0 + self.fonts.measure(Face::Ui, jump_text, &label) + 8.0;
        (label, full)
    }

    /// Jump anywhere's box and top-bar quick actions at the strip's right end;
    /// the tabs scroll in what's left of them and `+`.
    fn jump_and_top_bar(&mut self, pieces: &Pieces) -> (JumpBox, TopBarPlan, MicPillPlan) {
        let (label, full) = self.jump_label();
        let resting = strip::resting(&pieces.sizes);
        let mic = mic_pill::plan(self.w, self.look, self.fonts);
        let strip_after_mic = (self.strip.w - mic.reserved).max(0.0);
        let top_bar = top_bar_actions::plan(
            self.w,
            self.look,
            self.fonts,
            StripBudget {
                strip_w: strip_after_mic,
                resting,
                jump_full: full,
                other_controls: top_bar_actions::GAP_TO_JUMP + strip::PLUS + 2. * strip::GAP,
            },
        );
        let avail = (strip_after_mic - top_bar.reserved).max(0.0);
        let (width, room) = strip::ends(resting, avail, full);
        (JumpBox { label, full, width, room }, top_bar, mic)
    }

    /// The pieces placed in `room`, and the scene told where the strip
    /// is and how far it scrolls.
    fn lay_out(&mut self, pieces: &Pieces, room: f32) -> Laid {
        let selected = (0..pieces.what.len()).find(|i| match &pieces.what[*i] {
            What::Tab(_, t, _) => self.shown == Some(*t),
            What::Gap => self.lifted_tab.is_some() && self.shown == self.lifted_tab,
            _ => false,
        });
        // The selected tab is kept in view, but not while a tab or a group is
        // dragged: then the strip scrolls only for a pointer at or past one of
        // its ends, never for where what's dragged landed, which would slide
        // another tab under a pointer that hasn't moved.
        let keep = selected.filter(|_| self.look.dragging.is_none());
        let placed = strip::place(&pieces.sizes, room, self.w.win().strip_scroll, keep);
        let view = Rect::new(self.strip.x, self.strip.y, room, size::TAB_STRIP);
        self.s.strip = Some(view);
        self.s.strip_scroll = placed.scroll;
        self.s.strip_most = (placed.content - room).max(0.0);
        let dragged_group = match self.look.dragging {
            Some(StripDrag::Group(t)) => self.groups.iter().position(|g| g.tabs.contains(&t)),
            _ => None,
        };
        // What's dragged is bordered by the focus ring as it was before the
        // focused pane's border went to full strength: at 20%.
        let ui = &self.look.theme.ui;
        let lifted_border = over(ui.focus.with_alpha(0.2), ui.window);
        Laid { placed, view, room, dragged_group, lifted_border, lifted_at: None }
    }

    /// The shown tab's group on its pill, and a dragged group on its
    /// backdrop.
    fn draw_group_backdrops(&mut self, pieces: &Pieces, laid: &Laid) {
        let ui = &self.look.theme.ui;
        let span = |gi| group_span(&pieces.what, &laid.placed, self.strip.x, gi);
        // Floating, the shown tab's group sits on a dark pill.
        if let Some(ends) =
            chrome::pill_group(&self.groups, self.shown).filter(|_| laid.dragged_group.is_none()).and_then(span)
        {
            chrome::group_pill(self.s, self.look.theme, self.band, laid.view, ends);
        }
        // A group being dragged sits on a faint backdrop, label to last tab.
        if let Some(std::ops::Range { start: x0, end: x1 }) = laid.dragged_group.and_then(span) {
            let backdrop = Rect::new(x0 - 2.0, self.ty, x1 - x0 + 4.0, size::TAB);
            self.s.boxed(backdrop, ui.selected.with_alpha(0.5), laid.lifted_border, 1.0, 7.0);
        }
    }

    /// Each piece where it was laid, a lifted tab where the pointer holds it.
    fn draw_pieces(&mut self, pieces: &Pieces, laid: &Laid) {
        let mut position = 0;
        for (i, piece) in pieces.what.iter().enumerate() {
            let (x, width, in_view) = match (i < laid.placed.x.len(), laid.lifted_at) {
                (false, Some((left, width))) => (left, width, true),
                _ => (
                    self.strip.x + laid.placed.x[i] - laid.placed.scroll,
                    laid.placed.w[i],
                    laid.placed.in_view(i, laid.room),
                ),
            };
            let rect = Rect::new(x, self.ty, width, size::TAB);
            match piece {
                What::Gap => self.draw_gap(rect, in_view, laid.lifted_border),
                // Floating, the space between groups is the divider.
                What::Divider if self.look.theme.chrome.is_some() => {}
                What::Divider => {
                    let line = Rect::new(x + 3.0, self.strip.y + (size::TAB_STRIP - 14.0) / 2.0, 1.0, 14.0);
                    self.s.rect(line, self.look.theme.ui.tab_divider, 0.0);
                }
                What::Label(gi, label, short) => {
                    let text = if laid.placed.short_labels { short.clone() } else { label.clone() };
                    self.draw_label(*gi, text, rect, laid);
                }
                What::Tab(group, tab, title) => {
                    self.draw_tab(&PlacedTab { group: *group, tab: *tab, title, rect, in_view, position }, laid.view);
                    position += 1;
                }
            }
        }
    }

    /// Where it lands: a faint slot the others made way for.
    fn draw_gap(&mut self, rect: Rect, in_view: bool, lifted_border: Rgba) {
        self.s.boxed(rect, self.look.theme.ui.selected.with_alpha(0.35), lifted_border, 1.0, 7.0);
        if let Some(tab) = self.lifted_tab {
            self.s.tabs.push((tab, rect, in_view));
        }
    }

    /// Group `gi`'s label, `text`, at `rect`.
    fn draw_label(&mut self, gi: usize, text: Shown, rect: Rect, laid: &Laid) {
        let ui = &self.look.theme.ui;
        let g = &self.groups[gi];
        let left = if gi == 0 { 2.0 } else { 4.0 };
        // Brighter than the board's label colour (the owner,
        // 2026-11-12): the sidebar rows' text.
        let mut colour = if laid.dragged_group == Some(gi) { ui.text } else { ui.secondary };
        if g.dimmed {
            colour = colour.with_alpha(DIMMED);
        }
        self.s.items.push(Item::Text {
            x: rect.x + left,
            baseline: baseline(self.fonts, Face::Ui, self.small, self.ty, size::TAB),
            face: Face::Ui,
            size: self.small,
            spacing: 0.0,
            colour,
            text: text.clone(),
        });
        self.s.labels.push((g.tabs[0], rect, text.text().to_string()));
        if let (Some(hit), Some(label)) = (clip(rect, laid.view), &g.label) {
            let label = self.look.languages.show(label);
            self.s.hit_area(hit, Target::GroupLabel(g.tabs[0]), label);
        }
    }
}

/// Group `gi`'s span in the strip, its label to its last tab, with the
/// strip's pieces `placed` from `origin`.
fn group_span(what: &[What], placed: &strip::Placed, origin: f32, gi: usize) -> Option<std::ops::Range<f32>> {
    let mut mine = (0..what.len()).filter(|i| matches!(&what[*i], What::Label(g, ..) | What::Tab(g, ..) if *g == gi));
    let a = mine.next()?;
    let b = mine.next_back().unwrap_or(a);
    Some(origin + placed.x[a] - placed.scroll..origin + placed.x[b] + placed.w[b] - placed.scroll)
}
