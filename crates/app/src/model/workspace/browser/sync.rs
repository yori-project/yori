//! Browser helper synchronization, tab/tree overlay placement, viewport sizing,
//! and device-local `layout.json` save/restore.

use super::{BROWSER_BAR_H, NewBrowser};
use crate::model::browser::placement::{BesideOverlay, overlay_into_node};
use crate::model::browser::protocol::{HelperMsg, HostMsg};
use crate::model::browser::state::{BrowserEffect, BrowserNotice, SavedBrowser};
use crate::model::browser::{
    BrowserId, BrowserMode, BrowserPane, BrowserPlace, RuntimeStatus, strip_query_for_save, url_allowed,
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
        let key = (width, height, (scale * 100.0).round() as u32);
        if !self.browsers.created.contains(&b.id) {
            let locked_origin = match &b.mode {
                BrowserMode::RemoteDesktop { .. } => crate::model::browser::tailremote::origin_of(&b.url),
                _ => None,
            };
            self.browsers.created.insert(b.id);
            self.browsers.last_sent_size.insert(pane, key);
            self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Create {
                id: b.id.0,
                url: b.url.clone(),
                width,
                height,
                scale,
                profile: b.profile_kind().to_string(),
                locked_origin,
            })));
        } else if self.browsers.last_sent_size.get(&pane) != Some(&key) {
            self.browsers.last_sent_size.insert(pane, key);
            self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Resize {
                id: b.id.0,
                width,
                height,
                scale,
            })));
        }
    }

    fn on_browser_helper_exited(&mut self, is_agent: bool) {
        let affected: Vec<(PaneId, BrowserId)> = self
            .browsers
            .panes
            .values()
            .filter(|b| (b.profile_kind() == "preview") == is_agent)
            .map(|b| (b.pane, b.id))
            .collect();
        for (pane, id) in affected {
            self.browsers.created.remove(&id);
            self.browsers.last_sent_size.remove(&pane);
            if let Some(b) = self.browsers.panes.get_mut(&pane) {
                b.frame_seq = 0;
                b.status = RuntimeStatus::Failed("Browser helper stopped unexpectedly.".into());
            }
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
        if let Some(b) = self.browsers.get_by_id_mut(BrowserId(id)) {
            b.frame_seq = seq;
            b.frame_size = (width, height);
            self.version += 1;
        }
    }

    fn apply_helper_state(&mut self, id: u64, text: (String, String), flags: (bool, bool, bool)) {
        let Some(b) = self.browsers.get_by_id_mut(BrowserId(id)) else { return };
        let (url, title) = text;
        let (loading, back, forward) = flags;
        b.url = url.clone();
        if !b.editing_address {
            b.address = if url == "about:blank" { String::new() } else { url };
        }
        b.title = title;
        b.loading = loading;
        b.can_back = back;
        b.can_forward = forward;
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
                Some(SavedBrowser {
                    id: b.id.to_string(),
                    mode: "browse".into(),
                    url: strip_query_for_save(&b.url),
                    machine,
                    session,
                    port: None,
                    window,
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
            let url = if url_allowed(&entry.url) { entry.url.clone() } else { "about:blank".into() };
            self.insert_browser(NewBrowser {
                pane,
                place: BrowserPlace::Tab { place, tab },
                mode: BrowserMode::Browse,
                url,
                editing_address: false,
            });
        }
    }

    fn collect_browser_viewports(&self) -> Vec<(PaneId, u32, u32, f32)> {
        let mut out = Vec::new();
        let scale = self.browsers.scale.clamp(1.0, 4.0);
        for (window, v) in self.windows() {
            let Some(g) = v.geometry else { continue };
            for tab in self.layout.tabs_in(window) {
                for (pane, rect) in tab.root.rects(g.pane_area, g.gap) {
                    if self.browsers.contains(pane) {
                        let w = ((rect.w - 2.0).floor() as u32).max(MIN_VIEW_PX);
                        let h = ((rect.h - BROWSER_BAR_H - 1.0).floor() as u32).max(MIN_VIEW_PX);
                        out.push((pane, w, h, scale));
                    }
                }
            }
        }
        out
    }
}
