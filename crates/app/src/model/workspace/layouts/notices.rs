//! Quiet lines remembered separately from each window’s current pick.
use super::{WindowId, Workspace, names, says};
use crate::model::blocks::{Block, LayoutPiece};
use crate::model::placement::{PaneInsides, PanesView, Placement};

impl Workspace {
    /// Only a deliberate pick gets this line, never a reload or a launch.
    pub(super) fn warn_on_pick(&mut self, window: WindowId, name: &str) {
        let Some(placement) = self.placement_of(window) else { return };
        let line = if self.layouts.warned.iter().any(|old| names::same(old, name)) {
            None
        } else {
            let (driver, mic) = self.visible_indicators(window, &placement);
            let presence = (!driver).then(|| says::hidden_presence().into());
            let microphone = (!mic).then(|| says::hidden_mic().into());
            crate::language::Said::line(presence.into_iter().chain(microphone))
        };
        let Some(view) = self.windows.get_mut(&window) else { return };
        view.layout.check_contrast = true;
        view.layout_notice = line;
        if view.layout_notice.is_some() {
            self.layouts.warned.push(name.into());
        }
    }

    fn visible_indicators(&self, window: WindowId, placement: &Placement) -> (bool, bool) {
        let places = placement.places();
        let state = &self.windows[&window];
        // Views with attached panes alone miss empty groups and unpicked
        // terminals. A pick is about the layout, including those blocks.
        let bars = places.open(Block::Panes).chain(places.open(Block::Terminal));
        let bars = bars.filter_map(|(place, spot)| {
            let insides = state.geometry.map_or(PaneInsides::UNMEASURED, |g| g.at_node(state, &place.id).insides());
            let view = PanesView::in_block(&places, place, spot, insides)?;
            let visible = if place.block == Some(Block::Terminal) {
                view.shows_bar(view.area())
            } else {
                self.group_shows_bar(window, &view)
            };
            visible.then_some(place)
        });
        let mut driver = false;
        let mut mic = placement.shows_block(Block::Tabs)
            && places.open(Block::Tabs).any(|(place, _)| place.draws.includes(LayoutPiece::Mic));
        for bar in bars {
            driver |= bar.draws.includes(LayoutPiece::Driver);
            mic |= bar.draws.includes(LayoutPiece::Mic);
        }
        (driver, mic)
    }

    fn group_shows_bar(&self, window: WindowId, view: &PanesView) -> bool {
        let Some(tab) = self.layout.tab_shown_in(window, view.node()).and_then(|id| self.layout.tab(id)) else {
            return view.shows_bar(view.area());
        };
        let zoomed = match self.layout.groups.get(&window) {
            Some(groups) => groups.zoomed(view.node(), tab),
            None => self.group_zoom(window),
        };
        if zoomed.is_some() {
            return view.shows_bar(view.area());
        }
        tab.root.rects(view.area(), view.insides.gap).iter().any(|(_, rect)| view.shows_bar(*rect))
    }

    pub(crate) fn warn_contrast(&mut self) -> bool {
        if !self.win().layout.check_contrast {
            return false;
        }
        let name = self.win().layout.showing();
        if self.layouts.low_contrast.iter().any(|old| names::same(old, name)) {
            return false;
        }
        self.layouts.low_contrast.push(name.to_owned());
        self.layout_changed = true;
        let view = self.win_mut();
        let notices = view.layout_notice.take().into_iter().chain([says::low_contrast().into()]);
        view.layout_notice = crate::language::Said::line(notices);
        true
    }
}
