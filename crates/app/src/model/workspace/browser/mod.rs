//! Workspace operations for embedded Browser panes (Gate M8g):
//! opening tabs, splitting beside terminals, port previewing, divider
//! resizing, address-bar editing, and click handling.

mod address;
mod agent;
mod agent_open;
#[cfg(test)]
mod agent_tests;
mod remote_desktop;
mod sync;
mod tabs;
#[cfg(test)]
mod tests;

use super::super::browser::agent::AgentConsent;
use super::super::browser::manifest::is_local_preview_url;
use super::super::browser::protocol::HostMsg;
use super::super::browser::state::{AddressEdit, BrowserEffect};
use super::super::browser::{
    BrowserInstallProgress, BrowserMode, BrowserPane, BrowserPlace, BrowserTab, Hit, RuntimeStatus, normalise_address,
    url_allowed,
};
use super::super::forwards::{Asker, ForwardsEffect};
use super::super::layout::{Axis, PaneId};
use super::super::machines::MachineId;
use super::{Effect, SystemOpen, Workspace};
use crate::language::Said;
use crate::language::messages::{browser as words, refusals};
use yori_client::forwards::Forwarded;

pub use super::super::browser::{AGENT_BANNER_H, BROWSER_BAR_H, BROWSER_TAB_BAR_H};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LaunchRuntime {
    Now,
    OnAllow,
}

pub(super) struct NewBrowser {
    pub(super) pane: PaneId,
    pub(super) place: BrowserPlace,
    pub(super) mode: BrowserMode,
    pub(super) url: String,
    pub(super) editing_address: bool,
    pub(super) launch: LaunchRuntime,
}

impl Workspace {
    /// Open a new standalone Browser tab, optionally grouped with the active session.
    pub fn open_browser_tab(&mut self, url: Option<String>) -> PaneId {
        let place = self.layout.active().and_then(|t| self.place_of_tab(t.id).cloned());
        let pane = self.layout.new_pane_id();
        let tab = self.layout.new_tab_id();
        self.insert_browser(NewBrowser {
            pane,
            place: BrowserPlace::Tab { place, tab },
            mode: BrowserMode::Browse,
            url: initial_url(url.as_deref()),
            editing_address: url.is_none(),
            launch: LaunchRuntime::Now,
        });
        self.finish_browser_change(pane);
        pane
    }

    /// Split a new Browser pane beside `anchor` inside the anchor's tab.
    pub fn split_browser_beside(&mut self, anchor: PaneId, axis: Axis, url: Option<String>) -> Result<PaneId, Said> {
        if self.layout.tab_of(anchor).is_none() {
            return Err(refusals::pane_closed().into());
        }
        let pane = self.layout.new_pane_id();
        self.insert_browser(NewBrowser {
            pane,
            place: BrowserPlace::Beside { anchor, axis, ratio: 0.5 },
            mode: BrowserMode::Browse,
            url: initial_url(url.as_deref()),
            editing_address: url.is_none(),
            launch: LaunchRuntime::Now,
        });
        self.finish_browser_change(pane);
        Ok(pane)
    }

    /// Open (or focus existing) Preview browser pane for `remote_port` on `source_pane`'s machine.
    pub fn preview_port(&mut self, source_pane: PaneId, remote_port: u16) -> Result<PaneId, Said> {
        let machine = self.panes.get(&source_pane).ok_or_else(refusals::pane_closed)?.machine.clone();
        if let Some(existing) = self.find_preview(&machine, remote_port) {
            self.layout.focus(existing);
            self.relayout();
            return Ok(existing);
        }
        let local_port = self.resolve_local_port(&machine, remote_port);
        let pane = self.layout.new_pane_id();
        self.insert_browser(NewBrowser {
            pane,
            place: BrowserPlace::Beside { anchor: source_pane, axis: Axis::Right, ratio: 0.5 },
            mode: BrowserMode::Preview { machine: machine.clone(), remote_port, local_port, path: "/".into() },
            url: format!("http://localhost:{remote_port}/"),
            editing_address: false,
            launch: LaunchRuntime::Now,
        });
        if let Some(local) = local_port {
            self.effects.push(Effect::Browser(BrowserEffect::SetPreviewRoute { remote_port, local_port: local }));
        } else {
            self.browsers.pending_previews.entry((machine.clone(), remote_port)).or_default().push(pane);
            self.effects.push(Effect::Forwards(ForwardsEffect::Open {
                machine,
                port: remote_port,
                asker: Asker::Preview(pane, remote_port),
            }));
        }
        self.finish_browser_change(pane);
        Ok(pane)
    }

    /// Complete or fail a pending Preview forward opened by the daemon.
    pub(super) fn on_preview_forwarded(
        &mut self,
        browser_pane: PaneId,
        remote_port: u16,
        result: Result<Forwarded, Said>,
    ) {
        match result {
            Ok(forwarded) => {
                let local_port = forwarded.forward.local;
                if let Some(b) = self.browsers.panes.get_mut(&browser_pane)
                    && let BrowserMode::Preview { local_port: slot, .. } = &mut b.mode
                {
                    *slot = Some(local_port);
                }
                self.effects.push(Effect::Browser(BrowserEffect::SetPreviewRoute { remote_port, local_port }));
                self.effects.push(Effect::Browser(BrowserEffect::EnsureRuntime));
                self.sync_browser_sizes();
                self.version += 1;
            }
            Err(why) => {
                let msg = self.languages.show(&why).text().to_owned();
                if let Some(b) = self.browsers.panes.get_mut(&browser_pane) {
                    b.status = RuntimeStatus::Failed(msg);
                }
                self.say(why);
                self.version += 1;
            }
        }
    }

    /// Close a browser pane if `pane` is one; returns `true` when handled.
    pub fn close_browser(&mut self, pane: PaneId) -> bool {
        let Some(removed) = self.browsers.panes.remove(&pane) else { return false };
        self.browsers.order.retain(|p| *p != pane);
        for tab in &removed.tabs {
            self.browsers.last_sent_size.remove(&tab.id);
            self.browsers.created.remove(&tab.id);
            self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Close { id: tab.id.0 })));
        }
        self.cancel_browser_agent(&removed, "browser pane closed");
        self.reanchor_children(pane, &removed.place);
        self.maybe_clear_preview_route(&removed.mode);
        self.maybe_clear_allowed_host(&removed.mode);
        self.rebuild();
        self.relayout();
        self.layout_changed = true;
        true
    }

    /// Handle a click on a Browser pane control or viewport.
    pub fn browser_click(&mut self, hit: Hit) {
        match hit {
            Hit::Back(p) => self.send_nav_op(p, |id| HostMsg::Back { id }),
            Hit::Forward(p) => self.send_nav_op(p, |id| HostMsg::Forward { id }),
            Hit::Reload(p) => self.reload_or_reprobe(p),
            Hit::Address(p) => {
                self.layout.focus(p);
                self.browser_address_edit(p, AddressEdit::Focus);
            }
            Hit::OpenExternal(p) => self.open_browser_external(p),
            Hit::Close(p) => {
                self.close_browser(p);
            }
            Hit::Install(_) => self.start_browser_install(),
            Hit::Viewport(p) => self.focus_browser_viewport(p),
            other => self.browser_click_action(other),
        }
    }

    /// True when any open browser pane is downloading/installing or starting
    /// its runtime and needs an active spinner / progress bar animation tick.
    pub fn browser_spins(&self) -> bool {
        self.browsers.panes.values().any(|b| {
            matches!(b.status, RuntimeStatus::Installing(_) | RuntimeStatus::Starting)
                || (b.status == RuntimeStatus::Ready && matches!(b.mode, BrowserMode::Preview { local_port: None, .. }))
        })
    }

    fn start_browser_install(&mut self) {
        let label = self.languages.show(&Said::from(words::installing())).text().to_string();
        let status = RuntimeStatus::Installing(BrowserInstallProgress::indeterminate(label));
        self.set_browser_runtime(status);
        self.effects.push(Effect::Browser(BrowserEffect::InstallRuntime));
    }

    fn focus_browser_viewport(&mut self, pane: PaneId) {
        self.layout.focus(pane);
        if let Some(b) = self.browsers.panes.get_mut(&pane) {
            let tab = b.active_tab_mut();
            tab.editing_address = false;
            tab.address_selected = false;
        }
        self.version += 1;
    }

    fn browser_click_action(&mut self, hit: Hit) {
        match hit {
            Hit::TabSelect(p, id) => self.select_browser_tab(p, id),
            Hit::TabClose(p, id) => {
                self.close_browser_tab(p, id);
            }
            Hit::TabNew(p) => {
                self.add_browser_tab(p, None, true);
            }
            Hit::AgentAllow(p) => self.browser_agent_allow(p),
            Hit::AgentDeny(p) => self.browser_agent_deny(p),
            Hit::AgentStop(p) => self.browser_agent_stop(p),
            other => self.browser_click_remote_desktop(other),
        }
    }

    fn browser_click_remote_desktop(&mut self, hit: Hit) {
        match hit {
            Hit::RemoteDesktopStart(p) => self.remote_desktop_start(p),
            Hit::RemoteDesktopRetry(p) => self.remote_desktop_retry(p),
            Hit::RemoteDesktopInstall(p) => self.remote_desktop_install(p),
            Hit::RemoteDesktopDocs(_) => self.remote_desktop_docs(),
            _ => {}
        }
    }

    /// Navigate browser `pane`'s active tab to user-entered `raw` URL.
    pub fn browser_navigate(&mut self, pane: PaneId, raw: &str) {
        let Some(url) = normalise_address(raw) else {
            self.say(Said::from(words::url_blocked()));
            return;
        };
        if self.browsers.expiry.blocks_public() && !is_local_preview_url(&url) {
            self.say(Said::from(words::expired_public_blocked()));
            return;
        }
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return };
        let tab = b.active_tab_mut();
        let id = tab.id;
        tab.url = url.clone();
        tab.address = if url == "about:blank" { String::new() } else { url.clone() };
        tab.editing_address = false;
        tab.address_selected = false;
        tab.loading = url != "about:blank";
        if self.browsers.created.contains(&id) {
            self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Navigate { id: id.0, url })));
        } else {
            self.sync_browser_sizes();
        }
        self.layout_changed = true;
        self.version += 1;
    }

    /// Resize a `BrowserPlace::Beside` split divider directly without touching daemon structures.
    pub(super) fn browser_resize_divider(&mut self, browser_pane: PaneId, ratio: f32) {
        if let Some(b) = self.browsers.panes.get_mut(&browser_pane)
            && let BrowserPlace::Beside { ratio: r, .. } = &mut b.place
        {
            *r = ratio.clamp(0.15, 0.85);
            self.rebuild();
            self.relayout();
            self.layout_changed = true;
        }
    }

    pub(super) fn insert_browser(&mut self, spec: NewBrowser) {
        let id = self.browsers.alloc_id();
        let tab = BrowserTab::new(id, spec.url, spec.editing_address);
        let b = BrowserPane {
            id,
            pane: spec.pane,
            place: spec.place,
            mode: spec.mode,
            tabs: vec![tab],
            active: 0,
            status: self.browsers.runtime.clone(),
            expiry: self.browsers.expiry,
            agent: AgentConsent::None,
        };
        self.browsers.panes.insert(spec.pane, b);
        self.browsers.order.push(spec.pane);
        if spec.launch == LaunchRuntime::Now {
            self.effects.push(Effect::Browser(BrowserEffect::EnsureRuntime));
        }
    }

    fn finish_browser_change(&mut self, pane: PaneId) {
        self.rebuild();
        self.layout.focus(pane);
        self.relayout();
        self.layout_changed = true;
    }

    fn find_preview(&self, machine: &MachineId, remote_port: u16) -> Option<PaneId> {
        self.browsers.panes.values().find_map(|b| match &b.mode {
            BrowserMode::Preview { machine: m, remote_port: p, .. } if m == machine && *p == remote_port => {
                Some(b.pane)
            }
            _ => None,
        })
    }

    fn resolve_local_port(&self, machine: &MachineId, remote_port: u16) -> Option<u16> {
        if machine == self.machines.local_id() {
            return Some(remote_port);
        }
        self.machines.forwards.of(machine, remote_port).map(|f| f.local)
    }

    fn maybe_clear_preview_route(&mut self, mode: &BrowserMode) {
        let BrowserMode::Preview { remote_port, .. } = mode else { return };
        let still_used = self
            .browsers
            .panes
            .values()
            .any(|b| matches!(b.mode, BrowserMode::Preview { remote_port: p, .. } if p == *remote_port));
        if !still_used {
            self.effects.push(Effect::Browser(BrowserEffect::ClearPreviewRoute { remote_port: *remote_port }));
        }
    }

    fn reanchor_children(&mut self, removed: PaneId, old_place: &BrowserPlace) {
        let fallback = match old_place {
            BrowserPlace::Beside { anchor, .. } => Some(*anchor),
            BrowserPlace::Tab { .. } => None,
        };
        let children: Vec<PaneId> = self
            .browsers
            .panes
            .values()
            .filter(|b| matches!(b.place, BrowserPlace::Beside { anchor, .. } if anchor == removed))
            .map(|b| b.pane)
            .collect();
        for child in children {
            let new_place = match fallback {
                Some(anchor) => BrowserPlace::Beside { anchor, axis: Axis::Right, ratio: 0.5 },
                None => BrowserPlace::Tab { place: None, tab: self.layout.new_tab_id() },
            };
            if let Some(b) = self.browsers.panes.get_mut(&child) {
                b.place = new_place;
            }
        }
    }

    fn reload_or_reprobe(&mut self, pane: PaneId) {
        let is_remote =
            self.browsers.panes.get(&pane).is_some_and(|b| matches!(b.mode, BrowserMode::RemoteDesktop { .. }));
        if is_remote {
            self.remote_desktop_retry(pane);
        } else {
            self.send_nav_op(pane, |id| HostMsg::Reload { id });
        }
    }

    fn send_nav_op(&mut self, pane: PaneId, build: impl FnOnce(u64) -> HostMsg) {
        self.layout.focus(pane);
        if let Some(b) = self.browsers.panes.get(&pane) {
            self.effects.push(Effect::Browser(BrowserEffect::Send(build(b.active_id().0))));
        }
        self.version += 1;
    }

    fn open_browser_external(&mut self, pane: PaneId) {
        let Some(b) = self.browsers.panes.get(&pane) else { return };
        let url = &b.active_tab().url;
        let external = match &b.mode {
            BrowserMode::Preview { local_port: Some(local), path, .. } => format!("http://localhost:{local}{path}"),
            _ if url != "about:blank" && url_allowed(url) => url.clone(),
            _ => return,
        };
        self.effects.push(Effect::SystemOpen(SystemOpen::Page(external)));
    }
}

pub(super) fn initial_url(url: Option<&str>) -> String {
    url.and_then(normalise_address).unwrap_or_else(|| "about:blank".to_string())
}
