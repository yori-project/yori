//! Frameless TailRemote Remote Desktop pane lifecycle in `Workspace`.

use super::{LaunchRuntime, NewBrowser};
use crate::language::messages::browser as words;
use crate::language::{Said, Theirs};
use crate::model::browser::protocol::HostMsg;
use crate::model::browser::state::BrowserEffect;
use crate::model::browser::tailremote::{
    RemoteDesktopStatus, TAILREMOTE_REPO_URL, host_port_of, install_terminal_command,
};
use crate::model::browser::{BrowserMode, BrowserPlace};
use crate::model::layout::{Axis, PaneId};
use crate::model::machines::{MachineId, Reach};
use crate::model::run::Run;
use crate::model::workspace::prompt::{Asked, Prompt};
use crate::model::workspace::{Effect, SystemOpen, Workspace};

impl Workspace {
    /// Open (or focus existing standalone tab) frameless Remote Desktop for `machine`.
    pub fn open_remote_desktop_tab(&mut self, machine: MachineId) -> PaneId {
        if let Some(existing) = self.existing_remote_desktop_tab(&machine) {
            self.layout.focus(existing);
            self.version += 1;
            return existing;
        }
        let pane = self.layout.new_pane_id();
        let tab = self.layout.new_tab_id();
        self.insert_browser(NewBrowser {
            pane,
            place: BrowserPlace::Tab { place: None, tab },
            mode: BrowserMode::RemoteDesktop {
                machine: machine.clone(),
                status: RemoteDesktopStatus::Checking,
                probe_gen: 1,
                authorized: None,
            },
            url: "about:blank".into(),
            editing_address: false,
            launch: LaunchRuntime::Now,
        });
        self.effects.push(Effect::Browser(BrowserEffect::ProbeTailRemote {
            pane,
            machine,
            start: false,
            probe_gen: 1,
        }));
        self.finish_browser_change(pane);
        pane
    }

    /// Split a frameless Remote Desktop pane beside `anchor` for that pane's machine.
    pub fn split_remote_desktop_beside(&mut self, anchor: PaneId, axis: Axis) -> Result<PaneId, Said> {
        let Some(machine) = self.panes.get(&anchor).map(|p| p.machine.clone()) else {
            return Err(crate::language::messages::refusals::no_pane().into());
        };
        let pane = self.layout.new_pane_id();
        self.insert_browser(NewBrowser {
            pane,
            place: BrowserPlace::Beside { anchor, axis, ratio: 0.5 },
            mode: BrowserMode::RemoteDesktop {
                machine: machine.clone(),
                status: RemoteDesktopStatus::Checking,
                probe_gen: 1,
                authorized: None,
            },
            url: "about:blank".into(),
            editing_address: false,
            launch: LaunchRuntime::Now,
        });
        self.effects.push(Effect::Browser(BrowserEffect::ProbeTailRemote {
            pane,
            machine,
            start: false,
            probe_gen: 1,
        }));
        self.finish_browser_change(pane);
        Ok(pane)
    }

    /// Apply a completed TailRemote probe or start result to `pane`, ignoring stale generations
    /// and reconciling proxy host authorization cleanly on every status transition.
    pub fn on_remote_desktop_probe(&mut self, pane: PaneId, probe_gen: u64, status: RemoteDesktopStatus) {
        let Some((machine, cur_gen)) = self.remote_desktop_meta(pane) else { return };
        if cur_gen != probe_gen || !self.machine_allows_remote_desktop(&machine) {
            return;
        }
        let next_endpoint = match &status {
            RemoteDesktopStatus::Ready { url } => host_port_of(url),
            _ => None,
        };
        let (id, prev_endpoint, url_changed) = self.apply_probe_transition(pane, status, next_endpoint.clone());
        self.reconcile_remote_desktop_endpoint(id, prev_endpoint, next_endpoint, url_changed);
        self.version += 1;
    }

    fn remote_desktop_meta(&self, pane: PaneId) -> Option<(MachineId, u64)> {
        match &self.browsers.panes.get(&pane)?.mode {
            BrowserMode::RemoteDesktop { machine, probe_gen, .. } => Some((machine.clone(), *probe_gen)),
            _ => None,
        }
    }

    fn reconcile_remote_desktop_endpoint(
        &mut self,
        id: crate::model::browser::BrowserId,
        prev_endpoint: Option<(String, u16)>,
        next_endpoint: Option<(String, u16)>,
        url_changed: bool,
    ) {
        if prev_endpoint != next_endpoint
            && let Some(old) = prev_endpoint
        {
            self.clear_endpoint_if_unused(old);
        }
        if let Some((host, port)) = next_endpoint {
            self.effects.push(Effect::Browser(BrowserEffect::AllowHost { host, port }));
            if url_changed && self.browsers.created.remove(&id) {
                self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Close { id: id.0 })));
            }
            self.sync_browser_sizes();
        } else if self.browsers.created.remove(&id) {
            self.effects.push(Effect::Browser(BrowserEffect::Send(HostMsg::Close { id: id.0 })));
        }
    }

    pub(super) fn remote_desktop_start(&mut self, pane: PaneId) {
        let already_starting = self.browsers.panes.get(&pane).is_some_and(|b| {
            matches!(&b.mode, BrowserMode::RemoteDesktop { status: RemoteDesktopStatus::Starting, .. })
        });
        if already_starting {
            return;
        }
        let Some((machine, probe_gen)) = self.bump_remote_desktop(pane, RemoteDesktopStatus::Starting) else {
            return;
        };
        self.effects.push(Effect::Browser(BrowserEffect::ProbeTailRemote { pane, machine, start: true, probe_gen }));
    }

    pub(super) fn remote_desktop_retry(&mut self, pane: PaneId) {
        let Some((machine, probe_gen)) = self.bump_remote_desktop(pane, RemoteDesktopStatus::Checking) else {
            return;
        };
        self.effects.push(Effect::Browser(BrowserEffect::EnsureRuntime));
        self.effects.push(Effect::Browser(BrowserEffect::ProbeTailRemote { pane, machine, start: false, probe_gen }));
    }

    pub(super) fn remote_desktop_install(&mut self, pane: PaneId) {
        let Some((machine, _)) = self.remote_desktop_meta(pane) else { return };
        if !self.machine_allows_remote_desktop(&machine) {
            return;
        }
        let mname = self.machines.get(&machine).map(|m| m.name.clone()).unwrap_or_else(|| machine.as_str().to_string());
        self.win_mut().prompt = Some(Prompt {
            text: words::desktop_install_prompt(Theirs::name(mname)).into(),
            confirm: words::desktop_install_confirm().into(),
            dimmed: None,
            action: Asked::InstallTailRemote { machine },
            pane: Some(pane),
        });
        self.version += 1;
    }

    pub(super) fn remote_desktop_docs(&mut self) {
        self.effects.push(Effect::SystemOpen(SystemOpen::Page(TAILREMOTE_REPO_URL.into())));
    }

    /// Open a visible terminal tab on `machine` running the verified TailRemote installer
    /// after the user explicitly confirmed the prompt.
    pub(in super::super) fn run_tailremote_install(&mut self, machine: MachineId) {
        if !self.machine_allows_remote_desktop(&machine) {
            return;
        }
        if let Err(why) = self.new_session_in(machine, None, Run::Command(install_terminal_command())) {
            self.say(why);
        }
    }

    /// Close all Remote Desktop panes belonging to `machine` (e.g. when removed or untrusted).
    pub(in super::super) fn close_remote_desktops_for_machine(&mut self, machine: &MachineId) {
        let panes: Vec<PaneId> = self
            .browsers
            .panes
            .values()
            .filter(|b| matches!(&b.mode, BrowserMode::RemoteDesktop { machine: m, .. } if m == machine))
            .map(|b| b.pane)
            .collect();
        for pane in panes {
            self.close_browser(pane);
        }
    }

    pub(super) fn maybe_clear_allowed_host(&mut self, mode: &BrowserMode) {
        let BrowserMode::RemoteDesktop { authorized: Some(ep), .. } = mode else { return };
        self.clear_endpoint_if_unused(ep.clone());
    }

    fn apply_probe_transition(
        &mut self,
        pane: PaneId,
        status: RemoteDesktopStatus,
        next_endpoint: Option<(String, u16)>,
    ) -> (crate::model::browser::BrowserId, Option<(String, u16)>, bool) {
        let b = self.browsers.panes.get_mut(&pane).expect("checked pane exists");
        let id = b.active_id();
        let BrowserMode::RemoteDesktop { status: slot, authorized, .. } = &mut b.mode else {
            unreachable!("checked RemoteDesktop mode");
        };
        let prev = std::mem::replace(authorized, next_endpoint);
        let next_url = match &status {
            RemoteDesktopStatus::Ready { url } => url.clone(),
            _ => "about:blank".into(),
        };
        let is_ready = matches!(status, RemoteDesktopStatus::Ready { .. });
        *slot = status;
        let tab = b.active_tab_mut();
        let url_changed = tab.url != next_url;
        tab.url = next_url;
        tab.loading = is_ready;
        (id, prev, url_changed)
    }

    fn clear_endpoint_if_unused(&mut self, endpoint: (String, u16)) {
        let still_used = self
            .browsers
            .panes
            .values()
            .any(|b| matches!(&b.mode, BrowserMode::RemoteDesktop { authorized: Some(ep), .. } if *ep == endpoint));
        if !still_used {
            self.effects.push(Effect::Browser(BrowserEffect::ClearAllowedHost { host: endpoint.0, port: endpoint.1 }));
        }
    }

    fn bump_remote_desktop(&mut self, pane: PaneId, next: RemoteDesktopStatus) -> Option<(MachineId, u64)> {
        let b = self.browsers.panes.get_mut(&pane)?;
        let BrowserMode::RemoteDesktop { machine, status, probe_gen, .. } = &mut b.mode else { return None };
        *probe_gen = probe_gen.saturating_add(1);
        *status = next;
        let out = (machine.clone(), *probe_gen);
        self.version += 1;
        Some(out)
    }

    fn machine_allows_remote_desktop(&self, machine: &MachineId) -> bool {
        self.machines.get(machine).is_some_and(|m| !m.is_shared() && !matches!(m.reach, Reach::NotTrusted { .. }))
    }

    fn existing_remote_desktop_tab(&self, machine: &MachineId) -> Option<PaneId> {
        self.browsers.panes.values().find_map(|b| {
            (matches!(b.place, BrowserPlace::Tab { .. })
                && matches!(&b.mode, BrowserMode::RemoteDesktop { machine: m, .. } if m == machine))
            .then_some(b.pane)
        })
    }
}
