//! The rectangles of a tab in each group, and which one sets its size.

use super::{PaneId, Rect, Size, Sizing, Workspace};
use crate::model::layout::{Tab, reading_order};
use crate::model::placement::PanesView;

impl Workspace {
    pub(crate) fn rects_in_group(&self, view: &PanesView) -> Vec<(PaneId, Rect)> {
        let Some(tab) = self.tab_shown_by(view.node()).and_then(|id| self.layout.tab(id)) else { return Vec::new() };
        let Some(g) = self.win().geometry else { return Vec::new() };
        if let Some(pane) = self.zoom_in_group(view, tab) {
            return vec![(pane, view.area())];
        }
        tab.root.rects(view.area(), g.gap)
    }

    pub(crate) fn zoom_in_group(&self, view: &PanesView, tab: &Tab) -> Option<PaneId> {
        let groups = self.layout.groups.get(&self.layout.current())?;
        groups.zoom.get(view.node()).copied().filter(|p| tab.stored_focus() == *p)
    }

    pub(super) fn all_group_rects(&self) -> Vec<(PaneId, Rect)> {
        let placement = self.placement();
        let views = placement.views();
        let mut rects = Vec::new();
        for view in views.groups() {
            rects.extend(self.rects_in_group(view).into_iter().map(|pair| (view.layer(), pair)));
        }
        rects.extend(views.blocks.iter().map(|(p, v)| (v.layer(), (*p, v.area()))));
        rects.sort_by_key(|(layer, _)| std::cmp::Reverse(*layer));
        rects.into_iter().map(|(_, pair)| pair).collect()
    }

    /// A tab gets one size, even when more than one group draws it. While
    /// off screen it follows the last group to have shown it.
    pub(super) fn group_sizes(&self, sizing: &Sizing, tab: &Tab) -> Vec<(PaneId, Size)> {
        let Sizing { window, views, geometry: g, .. } = sizing;
        let groups = &self.layout.groups[window];
        let active = self.layout.active_in(*window).map(|t| t.id) == Some(tab.id);
        let other = views.others.iter().find(|(t, _)| t.id == tab.id).map(|(_, v)| v);
        let last =
            groups.last_used(tab.id).and_then(|n| views.others.iter().find(|(_, v)| v.node() == n)).map(|(_, v)| v);
        let first = views.tab.as_ref().filter(|_| active);
        let view = first.or(other).or(last).or(views.tab.as_ref()).or_else(|| views.others.first().map(|(_, v)| v));
        let Some(view) = view else { return Vec::new() };
        let zoom = groups.zoom.get(view.node()).filter(|p| **p == tab.stored_focus());
        tab.root
            .rects(view.area(), g.gap)
            .into_iter()
            .filter_map(|(pane, rect)| {
                let rect = if zoom == Some(&pane) { view.area() } else { rect };
                view.shows(rect, &g.insides()).then_some((pane, g.cells(rect)))
            })
            .collect()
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
