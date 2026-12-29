//! The rectangles of a tab in each group, and which one sets its size.

use super::{PaneId, Rect, SizedView, Sizing, Workspace};
use crate::model::layout::{Tab, reading_order};
use crate::model::placement::PanesView;

impl Workspace {
    pub(crate) fn rects_in_group(&self, view: &PanesView) -> Vec<(PaneId, Rect)> {
        let Some(tab) = self.tab_shown_by(view.node()).and_then(|id| self.layout.tab(id)) else { return Vec::new() };
        let Some(g) = self.win().geometry else { return Vec::new() };
        if let Some(pane) = self.zoom_in_group(view, tab) {
            return vec![(pane, view.area())];
        }
        tab.root.rects(view.area(), g.at_node(self.win(), view.node()).gap)
    }

    pub(crate) fn zoom_in_group(&self, view: &PanesView, tab: &Tab) -> Option<PaneId> {
        match self.layout.groups.get(&self.layout.current()) {
            Some(groups) => groups.zoomed(view.node(), tab),
            None => self.zoomed_pane(),
        }
    }

    pub(in super::super) fn all_group_rects(&self) -> Vec<(PaneId, Rect, super::NodeId)> {
        let placement = self.placement();
        let views = placement.views();
        let mut rects = Vec::new();
        for view in views.groups() {
            let panes = self.rects_in_group(view);
            rects.extend(panes.into_iter().map(|(id, rect)| (view.layer(), (id, rect, view.node().clone()))));
        }
        rects.extend(views.blocks.iter().map(|(p, v)| (v.layer(), (*p, v.area(), v.node().clone()))));
        rects.sort_by_key(|(layer, _)| std::cmp::Reverse(*layer));
        rects.into_iter().map(|(_, copy)| copy).collect()
    }

    pub(crate) fn pane_copies(&self) -> Vec<(PaneId, Rect, super::NodeId)> {
        if self.several_groups() {
            return self.all_group_rects();
        }
        let placement = self.placement();
        let views = placement.views();
        let mut copies = Vec::new();
        if let Some(view) = &views.tab {
            copies.extend(self.tab_pane_rects().into_iter().map(|(id, rect)| (id, rect, view.node().clone())));
        }
        copies.extend(
            views.blocks.iter().filter(|(_, v)| v.shows(v.area())).map(|(id, v)| (*id, v.area(), v.node().clone())),
        );
        if !views.blocks.is_empty() {
            copies.sort_by_key(|(pane, _, _)| std::cmp::Reverse(views.layer_of(*pane)));
        }
        copies
    }

    pub(crate) fn pane_at(&self, pane: PaneId, point: Option<(f32, f32)>) -> Option<(Rect, super::Geometry)> {
        let (rect, node) = self.copy_at(pane, point)?;
        let state = self.win();
        Some((rect, state.geometry?.at_node(state, &node)))
    }

    pub(crate) fn copy_at(&self, pane: PaneId, point: Option<(f32, f32)>) -> Option<(Rect, super::NodeId)> {
        let copies = self.pane_copies();
        let mut matching = copies.iter().filter(|(id, _, _)| *id == pane);
        let (_, rect, node) = matching
            .clone()
            .find(|(_, rect, id)| match point {
                Some((x, y)) => rect.contains(x, y),
                None => self.focused_group(id),
            })
            .or_else(|| matching.next())?;
        Some((*rect, node.clone()))
    }

    /// A tab gets one size, even when more than one group draws it. While
    /// off screen it follows the last group to have shown it.
    pub(super) fn group_sizes(&self, sizing: &Sizing, tab: &Tab) -> Vec<SizedView> {
        let Sizing { window, views, geometry, .. } = sizing;
        let Some(view) = self.sizing_group(*window, views, tab) else { return Vec::new() };
        let g = geometry.at_node(&self.windows[window], view.node());
        let (area, zoom) = match self.layout.groups.get(window) {
            Some(groups) => (view.area(), groups.zoomed(view.node(), tab)),
            None => {
                let Some(area) = g.pane_area else { return Vec::new() };
                (area, sizing.zoomed.map(|(p, _)| p))
            }
        };
        tab.root
            .rects(area, g.gap)
            .into_iter()
            .filter_map(|(pane, rect)| {
                self.sized_view(sizing, view, pane, if zoom == Some(pane) { area } else { rect })
            })
            .collect()
    }

    /// The same view supplies both size and program colour answers.
    pub(in super::super) fn sizing_group<'a>(
        &self,
        window: crate::model::layout::WindowId,
        views: &'a super::Views,
        tab: &Tab,
    ) -> Option<&'a PanesView> {
        let Some(groups) = self.layout.groups.get(&window) else { return views.tab.as_ref() };
        let visible = |v: &PanesView| v.shows(v.area());
        let shows = |v: &PanesView| self.layout.tab_shown_in(window, v.node()) == Some(tab.id);
        let focused = views.tab.as_ref().filter(|v| shows(v) && visible(v));
        let last = groups.last_used(tab.id).and_then(|n| views.groups().find(|v| v.node() == n && visible(v)));
        focused
            .or_else(|| last.filter(|v| shows(v)))
            .or_else(|| views.groups().find(|v| shows(v) && visible(v)))
            .or(last)
    }

    pub(in super::super) fn step_between_groups(&mut self, focused: PaneId, step: isize) {
        let placement = self.placement();
        let views = placement.views();
        let groups = &self.layout.groups[&self.layout.current()];
        let mut order = Vec::new();
        for place in &placement.places().drawn {
            let node = &place.id;
            let mut tabs = views.groups();
            if let Some(view) = tabs.find(|v| v.node() == node) {
                let rects = self.rects_in_group(view);
                order.extend(reading_order(&rects).into_iter().map(|p| (Some(node.clone()), p)));
            } else if let Some((pane, _)) = views.blocks.iter().find(|(_, v)| v.node() == node) {
                order.push((None, *pane));
            }
        }
        let Some(i) =
            order.iter().position(|(node, p)| *p == focused && node.as_ref().is_none_or(|n| n == &groups.active))
        else {
            return;
        };
        let (node, pane) = &order[(i as isize + step).rem_euclid(order.len() as isize) as usize];
        if let Some(node) = node {
            self.focus_group(node)
        }
        self.focus(*pane);
    }
}
