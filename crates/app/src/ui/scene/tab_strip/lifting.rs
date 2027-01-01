//! What's lifted over the strip, a tab or a pane, and where it would land:
//! the strip's pieces at their natural widths, the lifted one taken out,
//! and the gap the others make for it.

use super::{Pieces, TabStrip, What};
use crate::language::{Said, Shown};
use crate::model::layout::TabId;
use crate::model::strip;
use crate::ui::scene::TAB_OPEN;
use crate::ui::scene::strip_drag::{StripDrag, StripDrop};
use crate::ui::text::Face;

/// What's lifted over the strip.
pub(super) struct Lift {
    /// Its group.
    group: usize,
    /// Its width.
    pub(super) width: f32,
    /// The pointer's x.
    x: f32,
    /// A tab's id, title and place among its group's tabs; `None` for a pane.
    tab: Option<(TabId, Shown, usize)>,
}

/// Where what's lifted lands: what the strip says of a drop there, and the
/// piece the gap goes before.
struct Landing {
    drop: StripDrop,
    index: usize,
}

impl TabStrip<'_, '_> {
    /// Each label, divider and tab at its natural width (the board's:
    /// labels 11 px with padding 0 4px, the first 0 4px 0 2px; tabs
    /// padding 0 10px). A tab is its icon only; the hovered one (or the one
    /// being dragged) shows its title, up to 200 px, and its x. A tab of
    /// this window being dragged is what's lifted.
    pub(super) fn natural_pieces(&mut self) -> (Pieces, Option<Lift>) {
        let mut pieces = Pieces::default();
        let mut lift: Option<Lift> = None;
        for gi in 0..self.groups.len() {
            if gi > 0 {
                pieces.push(strip::Piece::Divider, What::Divider);
            }
            if let Some(name) = &self.names[gi] {
                let pad = if gi == 0 { 6.0 } else { 8.0 };
                let name = self.look.languages.show(name);
                let short = name.clone().cut_to(strip::short_label(name.text()));
                let natural = self.fonts.measure(Face::Ui, self.small, name.text()) + pad;
                let short_width = self.fonts.measure(Face::Ui, self.small, short.text()) + pad;
                pieces.push(strip::Piece::Label { natural, short: short_width }, What::Label(gi, name, short));
            }
            for (ti, tab) in self.groups[gi].tabs.clone().iter().enumerate() {
                let title = self.title(self.w.tab_title(*tab));
                let natural = if self.open(*tab) {
                    TAB_OPEN + self.fonts.measure(Face::Ui, self.base, title.text())
                } else {
                    strip::TAB_ICON
                };
                // A lifted tab leaves its place: the gap goes where it would land;
                // out of the strip, the strip closes up.
                if let Some(StripDrag::Tab { tab: t, x, out, foreign: false, .. }) = self.look.dragging
                    && t == *tab
                {
                    if out.is_none() {
                        lift = Some(Lift { group: gi, width: natural, x, tab: Some((t, title, ti)) });
                    }
                    continue;
                }
                pieces.push(strip::Piece::Tab { natural }, What::Tab(gi, *tab, title));
            }
        }
        (pieces, lift)
    }

    /// `title` as a tab says it, cut to its most.
    fn title(&mut self, title: Said) -> Shown {
        self.fonts.fit_shown(Face::Ui, self.base, self.look.languages.show(&title), TITLE_MOST)
    }

    /// Another window's tab over this strip: its session's group
    /// here makes way, as for a pane; with no group of it here it lands as
    /// its session's group does.
    pub(super) fn foreign_tab_lift(&mut self) -> Option<Lift> {
        let Some(StripDrag::Tab { tab, x, foreign: true, .. }) = self.look.dragging else { return None };
        let place = self.w.place_of_tab(tab)?;
        let gi = self.groups.iter().position(|g| g.place.as_ref() == Some(place))?;
        let title = self.title(self.w.tab_title(tab));
        Some(Lift { group: gi, width: TAB_OPEN + self.fonts.measure(Face::Ui, self.base, title.text()), x, tab: None })
    }

    /// A pane lifted over the strip makes way in its session's group.
    pub(super) fn pane_lift(&mut self) -> Option<Lift> {
        let Some(StripDrag::Pane { pane, at, private: false, .. }) = self.look.dragging else { return None };
        if !self.strip.contains(at.0, at.1) {
            return None;
        }
        let place = self.w.place_of_pane(pane)?;
        let gi = self.groups.iter().position(|g| g.place.as_ref() == Some(place))?;
        let title = self.title(self.w.panes.get(&pane)?.shown_title());
        Some(Lift {
            group: gi,
            width: TAB_OPEN + self.fonts.measure(Face::Ui, self.base, title.text()),
            x: at.0,
            tab: None,
        })
    }

    /// The gap for `lift` where it lands, and the strip told what a drop
    /// there does.
    pub(super) fn make_way(&mut self, pieces: &mut Pieces, lift: &Lift, room: f32) {
        let landing = self.landing(pieces, lift, room);
        self.s.strip_drop = Some(landing.drop);
        pieces.insert(landing.index, strip::Piece::Tab { natural: lift.width }, What::Gap);
    }

    /// Where the lifted one lands: by the pointer among its group's other
    /// tabs, as they lie without it, so nothing moves under the pointer as
    /// the gap opens. A tab over another session's group goes back where it
    /// was; a pane there goes to its group's end.
    fn landing(&self, pieces: &Pieces, lift: &Lift, room: f32) -> Landing {
        let Lift { group: gi, width: natural, x, ref tab } = *lift;
        let what = &pieces.what;
        let rest = strip::place(&pieces.sizes, room, self.w.win().strip_scroll, None);
        let at = |i: usize| self.strip.x + rest.x[i] - rest.scroll;
        let (mine, span) = group_pieces(what, gi);
        let start = span.first().map(|i| at(*i)).unwrap_or(x);
        let end = span.last().map(|i| at(*i) + rest.w[*i]).unwrap_or(x);
        let away = (gi > 0 && x < start - strip::GAP) || (gi + 1 < self.groups.len() && x > end + strip::GAP + natural);
        let slot = match (away, tab) {
            (true, Some((_, _, was))) => *was,
            (true, None) => mine.len(),
            (false, _) => mine.iter().filter(|i| at(**i) + rest.w[**i] / 2.0 < x).count(),
        };
        let before = mine.get(slot).and_then(|i| match &what[*i] {
            What::Tab(_, t, _) => Some(*t),
            _ => None,
        });
        // A tab away goes back; a pane at its group's end.
        let drop = if away && tab.is_some() { StripDrop::Away } else { StripDrop::At(before) };
        // The gap: before that tab, else after the group's last piece.
        let index = match mine.get(slot) {
            Some(i) => *i,
            None => span.last().map(|i| i + 1).unwrap_or(what.len()),
        };
        Landing { drop, index }
    }

    /// An Owner's pane of a shared session over the strip: its
    /// terminal would go to a session of its own, so a group makes way for
    /// it between the sessions' groups, at the boundary nearest the pointer
    /// (after the last of them: the window's own tabs stay at the end).
    pub(super) fn make_way_for_group(&mut self, pieces: &mut Pieces, room: f32) {
        let Some(StripDrag::Pane { pane, at, private: true, .. }) = self.look.dragging else { return };
        if !self.strip.contains(at.0, at.1) {
            return;
        }
        let bounds = self.group_bounds(pieces, room);
        let nearest = bounds.iter().min_by(|a, b| (a.1 - at.0).abs().total_cmp(&(b.1 - at.0).abs())).copied();
        let Some((index, _, before)) = nearest else { return };
        let Some(title) = self.w.panes.get(&pane).map(|p| p.shown_title()) else { return };
        let title = self.title(title);
        let natural = TAB_OPEN + self.fonts.measure(Face::Ui, self.base, title.text());
        self.s.strip_drop = Some(StripDrop::Group(before));
        // Its own group: a divider on the side another group is.
        if index > 0 {
            pieces.insert(index, strip::Piece::Divider, What::Divider);
            pieces.insert(index + 1, strip::Piece::Tab { natural }, What::Gap);
        } else {
            pieces.insert(0, strip::Piece::Tab { natural }, What::Gap);
            if pieces.what.len() > 1 && !matches!(pieces.what[1], What::Divider) {
                pieces.insert(1, strip::Piece::Divider, What::Divider);
            }
        }
    }

    /// Each boundary between the sessions' groups, and after the last of
    /// them: the piece it is before, where it is, and the first tab of the
    /// group after it.
    fn group_bounds(&self, pieces: &Pieces, room: f32) -> Vec<(usize, f32, Option<TabId>)> {
        let what = &pieces.what;
        let rest = strip::place(&pieces.sizes, room, self.w.win().strip_scroll, None);
        let left = |i: usize| self.strip.x + rest.x[i] - rest.scroll;
        let sessions = self.groups.iter().take_while(|g| g.place.is_some()).count();
        let first_of = |gi: usize| {
            (0..what.len()).find(|i| matches!(&what[*i], What::Label(g, ..) | What::Tab(g, ..) if *g == gi))
        };
        let mut bounds: Vec<(usize, f32, Option<TabId>)> = Vec::new();
        for (gi, g) in self.groups.iter().enumerate().take(sessions) {
            if let Some(i) = first_of(gi) {
                let i = before_divider(what, i);
                bounds.push((i, left(i), g.tabs.first().copied()));
            }
        }
        let end = first_of(sessions).map_or(what.len(), |i| before_divider(what, i));
        let end_x = if end < what.len() {
            left(end)
        } else {
            (0..what.len()).last().map(|i| left(i) + rest.w[i]).unwrap_or(self.strip.x)
        };
        bounds.push((end, end_x, None));
        bounds
    }

    /// A lifted tab is drawn last, over the rest, where the pointer holds
    /// it along the strip: its piece goes at the end, and this says where
    /// it is drawn (its left edge and width).
    pub(super) fn lift_over(&self, pieces: &mut Pieces, laid: &super::Laid, lift: Option<Lift>) -> Option<(f32, f32)> {
        let gap = pieces.what.iter().position(|p| matches!(p, What::Gap));
        let (Some(gap), Some(Lift { x, tab: Some((tab, title, _)), .. })) = (gap, lift) else { return None };
        let width = laid.placed.w[gap];
        let grab = match self.look.dragging {
            Some(StripDrag::Tab { grab, .. }) => grab.clamp(0.0, width),
            _ => 0.0,
        };
        let view = laid.view;
        let left = (x - grab).clamp(view.x, (view.right() - width).max(view.x));
        let group = self.groups.iter().position(|g| g.tabs.contains(&tab)).unwrap_or(0);
        pieces.what.push(What::Tab(group, tab, title));
        Some((left, width))
    }
}

/// The most of a title a tab shows, in pixels.
const TITLE_MOST: f32 = 200.0;

/// Group `gi`'s tabs, and its pieces label to last tab, by index.
fn group_pieces(what: &[What], gi: usize) -> (Vec<usize>, Vec<usize>) {
    let mine = (0..what.len()).filter(|i| matches!(&what[*i], What::Tab(g, ..) if *g == gi)).collect();
    let span =
        (0..what.len()).filter(|i| matches!(&what[*i], What::Tab(g, ..) | What::Label(g, ..) if *g == gi)).collect();
    (mine, span)
}

/// A group's boundary at its first piece `i`: before its divider, if it
/// has one.
fn before_divider(what: &[What], i: usize) -> usize {
    if i > 0 && matches!(what[i - 1], What::Divider) { i - 1 } else { i }
}
