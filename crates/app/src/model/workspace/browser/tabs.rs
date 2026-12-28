//! In-pane browser tab operations (add, select, close) for `Browse` and `Agent` panes.

use super::initial_url;
use crate::model::browser::protocol::HostMsg;
use crate::model::browser::state::BrowserEffect;
use crate::model::browser::{BrowserId, BrowserMode, BrowserTab};
use crate::model::layout::{Axis, PaneId};
use crate::model::workspace::{Effect, Workspace};

impl Workspace {
    /// Open a new tab inside browser `pane` (`Browse` or `Agent`) and make it active.
    pub fn add_browser_tab(&mut self, pane: PaneId, url: Option<String>, focus_address: bool) -> Option<BrowserId> {
        let supports = self.browsers.panes.get(&pane).is_some_and(|b| b.supports_tabs());
        if !supports {
            return None;
        }
        let tab_id = self.browsers.alloc_id();
        let target_url = initial_url(url.as_deref());
        let b = self.browsers.panes.get_mut(&pane)?;
        let prev = b.active_tab_mut();
        prev.editing_address = false;
        prev.address_selected = false;
        b.tabs.push(BrowserTab::new(tab_id, target_url, focus_address));
        b.active = b.tabs.len() - 1;
        let is_agent = b.uses_agent_helper();
        self.layout.focus(pane);
        self.effects.push(Effect::Browser(if is_agent {
            BrowserEffect::EnsureAgentRuntime
        } else {
            BrowserEffect::EnsureRuntime
        }));
        self.sync_browser_sizes();
        self.layout_changed = true;
        self.version += 1;
        Some(tab_id)
    }

    /// Switch the visible tab inside browser `pane` to `tab_id`.
    pub fn select_browser_tab(&mut self, pane: PaneId, tab_id: BrowserId) {
        self.layout.focus(pane);
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return };
        let Some(idx) = b.tabs.iter().position(|t| t.id == tab_id) else { return };
        if b.active == idx {
            self.version += 1;
            return;
        }
        let prev = b.active_tab_mut();
        prev.editing_address = false;
        prev.address_selected = false;
        b.active = idx;
        self.sync_browser_sizes();
        self.layout_changed = true;
        self.version += 1;
    }

    /// Close tab `tab_id` inside browser `pane` (closing the whole pane if it was the last tab).
    pub fn close_browser_tab(&mut self, pane: PaneId, tab_id: BrowserId) -> bool {
        let Some(b) = self.browsers.panes.get(&pane) else { return false };
        let Some(idx) = b.tabs.iter().position(|t| t.id == tab_id) else { return false };
        if b.tabs.len() <= 1 {
            return self.close_browser(pane);
        }
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return false };
        b.tabs.remove(idx);
        if idx < b.active {
            b.active -= 1;
        } else if b.active >= b.tabs.len() {
            b.active = b.tabs.len() - 1;
        }
        self.browsers.created.remove(&tab_id);
        self.browsers.last_sent_size.remove(&tab_id);
        self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Close { id: tab_id.0 })));
        self.sync_browser_sizes();
        self.layout_changed = true;
        self.version += 1;
        true
    }

    /// Open `url` inside Yori's embedded `Browse` browser: adds a tab to an
    /// existing `Browse` pane in `from_pane`'s tab (or the active tab), else
    /// splits beside `from_pane`, else opens a new Browser tab.
    pub fn open_url_in_browser(&mut self, from_pane: Option<PaneId>, url: String) -> PaneId {
        let tab_id = from_pane.and_then(|p| self.layout.tab_of(p)).or_else(|| self.layout.active()).map(|t| t.id);
        if let Some(existing) = tab_id.and_then(|tid| self.browse_pane_in_tab(tid)) {
            self.add_browser_tab(existing, Some(url), false);
            return existing;
        }
        if let Some(anchor) = from_pane
            && let Ok(pane) = self.split_browser_beside(anchor, Axis::Right, Some(url.clone()))
        {
            return pane;
        }
        self.open_browser_tab(Some(url))
    }

    fn browse_pane_in_tab(&self, tab_id: crate::model::layout::TabId) -> Option<PaneId> {
        let tab = self.layout.tab(tab_id)?;
        tab.root
            .panes()
            .into_iter()
            .find(|p| self.browsers.panes.get(p).is_some_and(|b| matches!(b.mode, BrowserMode::Browse)))
    }

    /// Close the active tab in browser `pane` (or the pane itself if only one tab remains).
    pub fn close_active_browser_tab(&mut self, pane: PaneId) -> bool {
        let Some(tab_id) = self.browsers.panes.get(&pane).map(|b| b.active_id()) else { return false };
        self.close_browser_tab(pane, tab_id)
    }

    /// Cycle the active tab inside browser `pane` by `delta` (`-1` previous, `+1` next).
    pub fn step_browser_tab(&mut self, pane: PaneId, delta: isize) {
        let Some(tab_id) = self.browsers.panes.get(&pane).and_then(|b| {
            let len = b.tabs.len();
            if len <= 1 {
                return None;
            }
            let next = (b.active as isize + delta).rem_euclid(len as isize) as usize;
            Some(b.tabs[next].id)
        }) else {
            return;
        };
        self.select_browser_tab(pane, tab_id);
    }

    /// Switch to the 0-based tab `index` inside browser `pane` (`usize::MAX` selects the last tab).
    pub fn select_browser_tab_index(&mut self, pane: PaneId, index: usize) {
        let Some(tab_id) = self.browsers.panes.get(&pane).and_then(|b| {
            let target = if index == usize::MAX { b.tabs.len().saturating_sub(1) } else { index };
            b.tabs.get(target).map(|t| t.id)
        }) else {
            return;
        };
        self.select_browser_tab(pane, tab_id);
    }
}

#[cfg(test)]
mod tests {
    use crate::model::browser::protocol::{HelperMsg, HostMsg};
    use crate::model::browser::state::{AddressEdit, BrowserEffect, BrowserNotice};
    use crate::model::browser::{BrowserMode, Hit, RuntimeStatus};
    use crate::model::workspace::Effect;
    use crate::model::workspace::tests::connected_one;

    #[test]
    fn browser_pane_tabs_add_switch_close_and_persist() {
        let (mut w, _) = connected_one();
        let pane = w.open_browser_tab(Some("https://first.example.com/a?q=1".into()));
        w.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready));
        let tab1 = w.browsers.panes[&pane].active_id();
        let _ = w.take_effects();

        w.browser_click(Hit::TabNew(pane));
        let tab2 = w.browsers.panes[&pane].active_id();
        assert_ne!(tab1, tab2);
        assert_eq!(w.browsers.panes[&pane].tabs.len(), 2);
        assert_eq!(w.browsers.panes[&pane].active, 1);
        assert!(w.browsers.panes[&pane].active_tab().editing_address);
        assert!(w.take_effects().iter().any(|e| matches!(
            e,
            Effect::Browser(BrowserEffect::Send(HostMsg::Create { id, .. })) if *id == tab2.0
        )));

        w.browser_address_edit(pane, AddressEdit::Insert("second.example.com/b#frag".into()));
        w.browser_address_edit(pane, AddressEdit::Submit);
        assert_eq!(w.browsers.panes[&pane].tabs[0].url, "https://first.example.com/a?q=1");
        assert_eq!(w.browsers.panes[&pane].tabs[1].url, "https://second.example.com/b#frag");

        w.on_browser_notice(BrowserNotice::Helper(HelperMsg::State {
            id: tab1.0,
            url: "https://first.example.com/a?q=1".into(),
            title: "First Page".into(),
            loading: false,
            back: false,
            forward: false,
        }));
        assert_eq!(w.browsers.panes[&pane].tabs[0].title, "First Page");

        let saved = w.saved();
        assert_eq!(saved.browsers.len(), 1);
        assert_eq!(
            saved.browsers[0].tabs,
            vec!["https://first.example.com/a".to_string(), "https://second.example.com/b".to_string()]
        );
        assert_eq!(saved.browsers[0].active_tab, Some(1));

        // Switching back to tab1, cycling via step_browser_tab, and closing tab2.
        w.select_browser_tab_index(pane, 0);
        assert_eq!(w.browsers.panes[&pane].active, 0);
        w.step_browser_tab(pane, 1);
        assert_eq!(w.browsers.panes[&pane].active, 1);
        w.step_browser_tab(pane, -1);
        assert_eq!(w.browsers.panes[&pane].active, 0);
        w.select_browser_tab_index(pane, usize::MAX);
        assert_eq!(w.browsers.panes[&pane].active, 1);
        w.browser_click(Hit::TabSelect(pane, tab1));
        assert_eq!(w.browsers.panes[&pane].active, 0);
        let _ = w.take_effects();
        w.browser_click(Hit::TabClose(pane, tab2));
        assert_eq!(w.browsers.panes[&pane].tabs.len(), 1);
        assert!(w.take_effects().iter().any(|e| matches!(
            e,
            Effect::Browser(BrowserEffect::Send(HostMsg::Close { id })) if *id == tab2.0
        )));

        assert!(w.close_active_browser_tab(pane));
        assert!(w.browsers.panes.is_empty());
    }

    #[test]
    fn terminal_links_open_in_yori_browser_by_default_and_reuse_browser_tabs() {
        use crate::model::workspace::LinkAction;

        let (mut w, pane) = connected_one();
        assert_eq!(w.open_link(pane, "https://example.com/one"), LinkAction::OpenedInBrowser);
        assert_eq!(w.browsers.panes.len(), 1);
        let browser_pane = *w.browsers.panes.keys().next().unwrap();
        assert_eq!(w.browsers.panes[&browser_pane].tabs.len(), 1);
        assert_eq!(w.browsers.panes[&browser_pane].active_tab().url, "https://example.com/one");

        assert_eq!(w.open_link(pane, "https://example.com/two"), LinkAction::OpenedInBrowser);
        assert_eq!(w.browsers.panes.len(), 1);
        assert_eq!(w.browsers.panes[&browser_pane].tabs.len(), 2);
        assert_eq!(w.browsers.panes[&browser_pane].active_tab().url, "https://example.com/two");

        assert_eq!(w.open_link(pane, "mailto:hi@example.com"), LinkAction::System);
        assert_eq!(w.open_link(pane, "file:///tmp/notes.txt"), LinkAction::Refused);

        // Clicking a port chip uses Yori's embedded browser by default (one button per port).
        w.open_port(pane, 5173).unwrap();
        assert!(
            w.browsers
                .panes
                .values()
                .any(|b| matches!(b.mode, BrowserMode::Preview { remote_port: 5173, local_port: Some(5173), .. }))
        );
    }
}
