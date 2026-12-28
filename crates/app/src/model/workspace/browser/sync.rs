//! Browser helper synchronization, tab/tree overlay placement, viewport sizing,
//! and device-local `layout.json` save/restore.

use super::{LaunchRuntime, NewBrowser};
use crate::model::browser::placement::{BesideOverlay, overlay_into_node};
use crate::model::browser::protocol::{HelperMsg, HostMsg};
use crate::model::browser::state::{BrowserEffect, BrowserNotice, SavedBrowser};
use crate::model::browser::{
    BrowserId, BrowserMode, BrowserPane, BrowserPlace, BrowserTab, RuntimeStatus, strip_query_for_save, url_allowed,
};
use crate::model::layout::{Node, PaneId, Tab, TabId, WindowId};
use crate::model::machines::{MachineId, Place};
use crate::model::persist::Saved;
use crate::model::workspace::{Effect, Workspace};
use std::collections::BTreeSet;
use yori_client::SessionId;
use yori_proto::keeping::OtherKeys;

const MIN_VIEW_PX: u32 = 64;

impl Workspace {
    /// Process a status or protocol event coming back from the browser host.
    pub fn on_browser_notice(&mut self, notice: BrowserNotice) {
        match notice {
            BrowserNotice::Runtime(status) => {
                let became_ready = status == RuntimeStatus::Ready && self.browsers.runtime != RuntimeStatus::Ready;
                self.set_browser_runtime(status);
                if became_ready {
                    self.browsers.created.clear();
                    self.browsers.last_sent_size.clear();
                    self.sync_browser_sizes();
                }
            }
            BrowserNotice::Expiry(expiry) => {
                if self.browsers.expiry != expiry {
                    self.browsers.expiry = expiry;
                    for b in self.browsers.panes.values_mut() {
                        b.expiry = expiry;
                    }
                    self.version += 1;
                    self.sync_browser_sizes();
                }
            }
            BrowserNotice::AgentCdpPort(port) => self.on_agent_cdp_port(port),
            BrowserNotice::Helper(msg) => self.on_browser_helper(msg),
            BrowserNotice::RemoteDesktop { pane, probe_gen, status } => {
                self.on_remote_desktop_probe(pane, probe_gen, status)
            }
            BrowserNotice::HelperExited { is_agent } => self.on_browser_helper_exited(is_agent),
        }
    }

    /// Overlay any `Beside` browser panes into a tab's terminal tree.
    pub(in super::super) fn overlay_browsers_in_tab(&self, root: Node) -> (Node, Vec<BrowserId>) {
        let splits: Vec<BesideOverlay> = self.browsers.beside_overlays();
        if splits.is_empty() {
            return (root, Vec::new());
        }
        overlay_into_node(root, &splits)
    }

    /// Place standalone browser tabs (and promote any `Beside` browser whose anchor closed).
    pub(in super::super) fn place_browser_tabs(&mut self, tabs: &mut Vec<Tab>, placed_beside: &BTreeSet<BrowserId>) {
        let orphans: Vec<PaneId> =
            self.browsers
                .order
                .iter()
                .copied()
                .filter(|p| {
                    self.browsers.panes.get(p).is_some_and(|b| {
                        matches!(b.place, BrowserPlace::Beside { .. }) && !placed_beside.contains(&b.id)
                    })
                })
                .collect();
        for pane in orphans {
            let tab = self.layout.new_tab_id();
            if let Some(b) = self.browsers.panes.get_mut(&pane) {
                b.place = BrowserPlace::Tab { place: None, tab };
            }
        }
        for pane in &self.browsers.order {
            if let Some(b) = self.browsers.panes.get(pane)
                && let BrowserPlace::Tab { tab, .. } = &b.place
            {
                tabs.push(Tab { id: *tab, root: Node::Pane(*pane), focus: *pane });
            }
        }
    }

    /// Session place for a standalone Browser tab, when grouped with one.
    pub(in super::super) fn browser_place_of_tab(&self, tab: TabId) -> Option<&Place> {
        self.browsers.by_tab(tab).and_then(|b| match &b.place {
            BrowserPlace::Tab { place, .. } => place.as_ref(),
            BrowserPlace::Beside { .. } => None,
        })
    }

    /// Ensure every ready browser has been created and resized to match its layout rect.
    pub(in super::super) fn sync_browser_sizes(&mut self) {
        if self.browsers.runtime != RuntimeStatus::Ready || self.browsers.panes.is_empty() {
            return;
        }
        let sizes = self.collect_browser_viewports();
        for (pane, w, h, scale) in sizes {
            self.sync_one_browser_size(pane, w, h, scale);
        }
    }

    /// Serialize device-local browser panes for `layout.json` (throwaway Agent panes are never saved).
    pub(in super::super) fn saved_browsers(&self) -> Vec<SavedBrowser> {
        self.browsers
            .order
            .iter()
            .filter_map(|p| self.browsers.panes.get(p))
            .filter_map(|b| self.saved_one_browser(b))
            .collect()
    }

    /// Restore device-local browsers from `layout.json`.
    pub(in super::super) fn restore_browsers(&mut self, saved: &Saved) {
        for entry in &saved.browsers {
            self.restore_one_browser(entry);
        }
    }

    pub(super) fn set_browser_runtime(&mut self, status: RuntimeStatus) {
        self.browsers.runtime = status.clone();
        for b in self.browsers.panes.values_mut() {
            b.status = status.clone();
        }
        self.version += 1;
    }

    fn sync_one_browser_size(&mut self, pane: PaneId, width: u32, height: u32, scale: f32) {
        let Some(b) = self.browsers.panes.get(&pane) else { return };
        if matches!(b.mode, BrowserMode::Preview { local_port: None, .. })
            || matches!(
                &b.mode,
                BrowserMode::RemoteDesktop { status, .. }
                    if !matches!(status, crate::model::browser::tailremote::RemoteDesktopStatus::Ready { .. })
            )
        {
            return;
        }
        let tab = b.active_tab();
        let tab_id = tab.id;
        let key = (width, height, (scale * 100.0).round() as u32);
        if !self.browsers.created.contains(&tab_id) {
            let locked_origin = match &b.mode {
                BrowserMode::RemoteDesktop { .. } => crate::model::browser::tailremote::origin_of(&tab.url),
                _ => None,
            };
            let url = tab.url.clone();
            let profile = b.profile_kind().to_string();
            self.browsers.created.insert(tab_id);
            self.browsers.last_sent_size.insert(tab_id, key);
            self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Create {
                id: tab_id.0,
                url,
                width,
                height,
                scale,
                profile,
                locked_origin,
            })));
        } else if self.browsers.last_sent_size.get(&tab_id) != Some(&key) {
            self.browsers.last_sent_size.insert(tab_id, key);
            self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Resize {
                id: tab_id.0,
                width,
                height,
                scale,
            })));
        }
    }

    fn on_browser_helper_exited(&mut self, is_agent: bool) {
        let affected: Vec<PaneId> = self
            .browsers
            .panes
            .values()
            .filter(|b| (b.profile_kind() == "preview") == is_agent)
            .map(|b| b.pane)
            .collect();
        for pane in affected {
            let Some(b) = self.browsers.panes.get_mut(&pane) else { continue };
            for tab in &mut b.tabs {
                self.browsers.created.remove(&tab.id);
                self.browsers.last_sent_size.remove(&tab.id);
                tab.frame_seq = 0;
            }
            b.status = RuntimeStatus::Failed("Browser helper stopped unexpectedly.".into());
        }
        if is_agent {
            self.on_agent_cdp_port(None);
        } else {
            self.browsers.runtime = RuntimeStatus::Failed("Browser helper stopped unexpectedly.".into());
        }
        self.version += 1;
    }

    fn on_browser_helper(&mut self, msg: HelperMsg) {
        match msg {
            HelperMsg::Ready { .. } => self.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready)),
            HelperMsg::Frame { id, width, height, seq, .. } => self.apply_helper_frame(id, width, height, seq),
            HelperMsg::State { id, url, title, loading, back, forward } => {
                self.apply_helper_state(id, (url, title), (loading, back, forward));
            }
            HelperMsg::Error { id, message } => self.apply_helper_error(id, message),
            HelperMsg::Closed { .. } => {}
        }
    }

    fn apply_helper_frame(&mut self, id: u64, width: u32, height: u32, seq: u64) {
        if let Some(tab) = self.browsers.tab_by_id_mut(BrowserId(id)) {
            tab.frame_seq = seq;
            tab.frame_size = (width, height);
            self.version += 1;
        }
    }

    fn apply_helper_state(&mut self, id: u64, text: (String, String), flags: (bool, bool, bool)) {
        let Some(tab) = self.browsers.tab_by_id_mut(BrowserId(id)) else { return };
        let (url, title) = text;
        let (loading, back, forward) = flags;
        tab.url = url.clone();
        if !tab.editing_address {
            tab.address = if url == "about:blank" { String::new() } else { url };
        }
        tab.title = title;
        tab.loading = loading;
        tab.can_back = back;
        tab.can_forward = forward;
        self.version += 1;
    }

    fn apply_helper_error(&mut self, id: u64, message: String) {
        if id == 0 {
            self.set_browser_runtime(RuntimeStatus::Failed(message));
        } else if let Some(b) = self.browsers.get_by_id_mut(BrowserId(id)) {
            b.status = RuntimeStatus::Failed(message);
            self.version += 1;
        }
    }

    fn saved_one_browser(&self, b: &BrowserPane) -> Option<SavedBrowser> {
        let window = self.layout.tab_of(b.pane).and_then(|t| self.layout.window_of(t.id)).map(|w| w.to_string());
        match &b.mode {
            BrowserMode::Agent { .. } | BrowserMode::RemoteDesktop { .. } => None,
            BrowserMode::Browse => {
                let (machine, session) = match &b.place {
                    BrowserPlace::Tab { place: Some(pl), .. } => {
                        (Some(pl.machine.as_str().to_string()), Some(pl.session.as_str().to_string()))
                    }
                    _ => (None, None),
                };
                let (tabs, active_tab) = if b.tabs.len() > 1 {
                    (b.tabs.iter().map(|t| strip_query_for_save(&t.url)).collect(), Some(b.active))
                } else {
                    (Vec::new(), None)
                };
                Some(SavedBrowser {
                    id: b.id.to_string(),
                    mode: "browse".into(),
                    url: strip_query_for_save(&b.active_tab().url),
                    machine,
                    session,
                    port: None,
                    window,
                    tabs,
                    active_tab,
                    other: OtherKeys::default(),
                })
            }
            BrowserMode::Preview { machine, remote_port, path, .. } => Some(SavedBrowser {
                id: b.id.to_string(),
                mode: "preview".into(),
                url: path.clone(),
                machine: Some(machine.as_str().to_string()),
                session: None,
                port: Some(*remote_port),
                window,
                tabs: Vec::new(),
                active_tab: None,
                other: OtherKeys::default(),
            }),
        }
    }

    fn restore_one_browser(&mut self, entry: &SavedBrowser) {
        let pane = self.layout.new_pane_id();
        let tab = self.layout.new_tab_id();
        if let Some(window) = entry.window.as_deref().and_then(WindowId::parse) {
            self.layout.place(tab, window);
        }
        if entry.mode == "preview"
            && let (Some(m), Some(port)) = (&entry.machine, entry.port)
        {
            let machine = MachineId::new(m.clone());
            let path = if entry.url.starts_with('/') { entry.url.clone() } else { "/".into() };
            let local_port = (machine == *self.machines.local_id()).then_some(port);
            let url = format!("http://localhost:{port}{path}");
            let mode = BrowserMode::Preview { machine, remote_port: port, local_port, path };
            self.insert_browser(NewBrowser {
                pane,
                place: BrowserPlace::Tab { place: None, tab },
                mode,
                url,
                editing_address: false,
                launch: LaunchRuntime::Now,
            });
            if let Some(local) = local_port {
                self.effects
                    .push(Effect::Browser(BrowserEffect::SetPreviewRoute { remote_port: port, local_port: local }));
            }
        } else {
            let place = entry
                .machine
                .as_ref()
                .zip(entry.session.as_ref())
                .map(|(m, s)| Place::new(MachineId::new(m.clone()), SessionId::new(s.clone())));
            let url = safe_restored_url(&entry.url);
            self.insert_browser(NewBrowser {
                pane,
                place: BrowserPlace::Tab { place, tab },
                mode: BrowserMode::Browse,
                url,
                editing_address: false,
                launch: LaunchRuntime::Now,
            });
            self.restore_extra_tabs(pane, entry);
        }
    }

    fn restore_extra_tabs(&mut self, pane: PaneId, entry: &SavedBrowser) {
        if entry.tabs.len() <= 1 {
            return;
        }
        let extra_ids: Vec<(BrowserId, String)> =
            entry.tabs.iter().skip(1).map(|raw| (self.browsers.alloc_id(), safe_restored_url(raw))).collect();
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return };
        b.tabs[0] = BrowserTab::new(b.tabs[0].id, safe_restored_url(&entry.tabs[0]), false);
        for (tid, turl) in extra_ids {
            b.tabs.push(BrowserTab::new(tid, turl, false));
        }
        b.active = entry.active_tab.unwrap_or(0).min(b.tabs.len() - 1);
    }

    fn collect_browser_viewports(&self) -> Vec<(PaneId, u32, u32, f32)> {
        let mut out = Vec::new();
        let scale = self.browsers.scale.clamp(1.0, 4.0);
        for (window, v) in self.windows() {
            let Some(g) = v.geometry else { continue };
            for tab in self.layout.tabs_in(window) {
                for (pane, rect) in tab.root.rects(g.pane_area, g.gap) {
                    if let Some(b) = self.browsers.panes.get(&pane) {
                        let w = ((rect.w - 2.0).floor() as u32).max(MIN_VIEW_PX);
                        let h = ((rect.h - b.chrome_height() - 2.0).floor() as u32).max(MIN_VIEW_PX);
                        out.push((pane, w, h, scale));
                    }
                }
            }
        }
        out
    }
}

fn safe_restored_url(raw: &str) -> String {
    if url_allowed(raw) { raw.to_string() } else { "about:blank".into() }
}
