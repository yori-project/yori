//! Workspace operations for embedded Browser panes (Gate M8g):
//! opening tabs, splitting beside terminals, port previewing, divider
//! resizing, address-bar editing, and click handling.

mod agent;
mod agent_open;
#[cfg(test)]
mod agent_tests;
mod sync;
#[cfg(test)]
mod tests;

use super::super::browser::agent::AgentConsent;
use super::super::browser::protocol::HostMsg;
use super::super::browser::state::{AddressEdit, BrowserEffect};
use super::super::browser::{
    BrowserMode, BrowserPane, BrowserPlace, Hit, RuntimeStatus, normalise_address, url_allowed,
};
use super::super::forwards::{Asker, ForwardsEffect};
use super::super::layout::{Axis, PaneId};
use super::super::machines::MachineId;
use super::{Effect, SystemOpen, Workspace};
use crate::language::Said;
use crate::language::messages::{browser as words, refusals};
use yori_client::forwards::Forwarded;

/// Height of the embedded browser pane's top toolbar in logical pixels.
pub const BROWSER_BAR_H: f32 = 34.0;

pub(super) struct NewBrowser {
    pub(super) pane: PaneId,
    pub(super) place: BrowserPlace,
    pub(super) mode: BrowserMode,
    pub(super) url: String,
    pub(super) editing_address: bool,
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
        self.browsers.last_sent_size.remove(&pane);
        self.browsers.created.remove(&removed.id);
        self.cancel_browser_agent(&removed, "browser pane closed");
        self.reanchor_children(pane, &removed.place);
        self.maybe_clear_preview_route(&removed.mode);
        self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Close { id: removed.id.0 })));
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
            Hit::Reload(p) => self.send_nav_op(p, |id| HostMsg::Reload { id }),
            Hit::Address(p) => {
                self.layout.focus(p);
                self.browser_address_edit(p, AddressEdit::Focus);
            }
            Hit::OpenExternal(p) => self.open_browser_external(p),
            Hit::Close(p) => {
                self.close_browser(p);
            }
            Hit::Install(_) => {
                let status =
                    RuntimeStatus::Installing(self.languages.show(&Said::from(words::installing())).text().into());
                self.set_browser_runtime(status);
                self.effects.push(Effect::Browser(BrowserEffect::InstallRuntime));
            }
            Hit::Viewport(p) => {
                self.layout.focus(p);
                if let Some(b) = self.browsers.panes.get_mut(&p) {
                    b.editing_address = false;
                    b.address_selected = false;
                }
                self.version += 1;
            }
            Hit::AgentAllow(p) => self.browser_agent_allow(p),
            Hit::AgentDeny(p) => self.browser_agent_deny(p),
            Hit::AgentStop(p) => self.browser_agent_stop(p),
        }
    }

    /// Apply a keyboard or paste edit to a Browser pane's address bar.
    pub fn browser_address_edit(&mut self, pane: PaneId, edit: AddressEdit) {
        if let AddressEdit::Submit = edit {
            let Some(raw) = self
                .browsers
                .panes
                .get(&pane)
                .filter(|b| !matches!(b.mode, BrowserMode::Preview { .. }))
                .map(|b| b.address.clone())
            else {
                return;
            };
            self.browser_navigate(pane, &raw);
            return;
        }
        let Some(b) = self.browsers.panes.get_mut(&pane).filter(|b| !matches!(b.mode, BrowserMode::Preview { .. }))
        else {
            return;
        };
        apply_address_edit(b, edit);
        self.version += 1;
    }

    /// Navigate browser `pane` to user-entered `raw` URL.
    pub fn browser_navigate(&mut self, pane: PaneId, raw: &str) {
        let Some(url) = normalise_address(raw) else {
            self.say(Said::from(words::url_blocked()));
            return;
        };
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return };
        let id = b.id;
        b.url = url.clone();
        b.address = if url == "about:blank" { String::new() } else { url.clone() };
        b.editing_address = false;
        b.address_selected = false;
        b.loading = url != "about:blank";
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
        let address = if spec.url == "about:blank" { String::new() } else { spec.url.clone() };
        let b = BrowserPane {
            id,
            pane: spec.pane,
            place: spec.place,
            mode: spec.mode,
            url: spec.url,
            address,
            editing_address: spec.editing_address,
            address_selected: false,
            title: String::new(),
            loading: false,
            can_back: false,
            can_forward: false,
            status: self.browsers.runtime.clone(),
            frame_seq: 0,
            frame_size: (0, 0),
            agent: AgentConsent::None,
        };
        self.browsers.panes.insert(spec.pane, b);
        self.browsers.order.push(spec.pane);
        self.effects.push(Effect::Browser(BrowserEffect::EnsureRuntime));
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

    fn send_nav_op(&mut self, pane: PaneId, build: impl FnOnce(u64) -> HostMsg) {
        self.layout.focus(pane);
        if let Some(b) = self.browsers.panes.get(&pane) {
            self.effects.push(Effect::Browser(BrowserEffect::Send(build(b.id.0))));
        }
        self.version += 1;
    }

    fn open_browser_external(&mut self, pane: PaneId) {
        let Some(b) = self.browsers.panes.get(&pane) else { return };
        let external = match &b.mode {
            BrowserMode::Preview { local_port: Some(local), path, .. } => format!("http://localhost:{local}{path}"),
            _ if b.url != "about:blank" && url_allowed(&b.url) => b.url.clone(),
            _ => return,
        };
        self.effects.push(Effect::SystemOpen(SystemOpen::Page(external)));
    }
}

fn initial_url(url: Option<&str>) -> String {
    url.and_then(normalise_address).unwrap_or_else(|| "about:blank".to_string())
}

fn apply_address_edit(b: &mut BrowserPane, edit: AddressEdit) {
    match edit {
        AddressEdit::Focus => focus_address(b),
        AddressEdit::SelectAll => {
            b.editing_address = true;
            b.address_selected = !b.address.is_empty();
        }
        AddressEdit::Clear => clear_address(b),
        AddressEdit::Insert(text) => insert_address(b, &text),
        AddressEdit::Backspace => backspace_address(b),
        AddressEdit::Cancel => cancel_address(b),
        AddressEdit::Submit => {}
    }
}

fn focus_address(b: &mut BrowserPane) {
    b.editing_address = true;
    if b.url != "about:blank" {
        b.address = b.url.clone();
    }
    b.address_selected = !b.address.is_empty();
}

fn insert_address(b: &mut BrowserPane, text: &str) {
    if b.address_selected {
        clear_address(b);
    }
    b.editing_address = true;
    b.address.push_str(&text.replace(['\r', '\n'], ""));
}

fn backspace_address(b: &mut BrowserPane) {
    if b.address_selected {
        clear_address(b);
    } else {
        b.editing_address = true;
        b.address.pop();
    }
}

fn cancel_address(b: &mut BrowserPane) {
    b.editing_address = false;
    b.address_selected = false;
    b.address = if b.url == "about:blank" { String::new() } else { b.url.clone() };
}

fn clear_address(b: &mut BrowserPane) {
    b.editing_address = true;
    b.address.clear();
    b.address_selected = false;
}
