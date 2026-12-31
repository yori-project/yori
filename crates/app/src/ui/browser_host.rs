//! Two isolated browser helpers. Personal browsing persists without remote debugging.
//! Agents and previews share an ephemeral profile with a loopback CDP port.

use super::browser_install::{auto_installs_on_demand, browser_expiry, find_helper_bin, install_runtime};
use super::browser_job::{self, ChildJob};
use super::browser_shm::{msg_browser_id, pick_free_loopback_port, read_helper_stdout, stop_helper};
use super::event_loop::send;
use super::user_event::UserEvent;
use crate::model::browser::RuntimeStatus;
use crate::model::browser::protocol::HostMsg;
use crate::model::browser::proxy::BrowserProxy;
use crate::model::browser::state::{BrowserEffect, BrowserNotice};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use winit::event_loop::EventLoopProxy;

/// Event delivered from either browser helper thread to `App`.
pub enum BrowserHostEvent {
    /// Model-level runtime status, Agent CDP port, or helper protocol notice.
    Notice(BrowserNotice),
    /// Decoded BGRA8888 frame copied from SHM, ready for `Gpu::upload_surface`.
    Frame { id: u64, width: u32, height: u32, bgra: Vec<u8> },
    /// Helper finished installing; host should launch it now.
    Installed,
    /// Helper installation failed; reset `installing` flag and surface the error.
    InstallFailed(String),
    /// Browser instance closed; release GPU texture.
    Closed(u64),
    /// A helper process exited unexpectedly; clear its tracked state and surfaces.
    HelperExited { is_agent: bool },
}

struct RunningHelper {
    child: Child,
    stdin: ChildStdin,
    cdp_port: Option<u16>,
    _job: Option<ChildJob>,
}

/// Manages two isolated `BrowserProxy` instances and two isolated `YoriBrowser`
/// child processes:
/// - `personal_proxy`: holds Remote Desktop Tailscale allowlist (never exposed to Agent/Preview).
/// - `agent_proxy`: holds Preview port routes only (never holds Remote Desktop allowlist).
pub struct BrowserHost {
    app_home: PathBuf,
    proxy_tx: Arc<Mutex<EventLoopProxy<UserEvent>>>,
    personal_proxy: Option<BrowserProxy>,
    agent_proxy: Option<BrowserProxy>,
    personal: Option<RunningHelper>,
    agent: Option<RunningHelper>,
    agent_ids: BTreeSet<u64>,
    installing: bool,
    want_agent_after_install: bool,
    pending_routes: Vec<(u16, u16)>,
    pending_allowed_hosts: Vec<(String, u16)>,
}

impl BrowserHost {
    /// Create a lazy browser host (spawns nothing until a Browser pane opens).
    pub fn new(app_home: PathBuf, proxy_tx: Arc<Mutex<EventLoopProxy<UserEvent>>>) -> Self {
        Self {
            app_home,
            proxy_tx,
            personal_proxy: None,
            agent_proxy: None,
            personal: None,
            agent: None,
            agent_ids: BTreeSet::new(),
            installing: false,
            want_agent_after_install: false,
            pending_routes: Vec::new(),
            pending_allowed_hosts: Vec::new(),
        }
    }

    /// Execute one local [`BrowserEffect`] queued by the workspace model.
    pub fn apply(&mut self, effect: BrowserEffect) {
        match effect {
            BrowserEffect::EnsureRuntime => self.ensure_personal(),
            BrowserEffect::EnsureAgentRuntime => self.ensure_agent(),
            BrowserEffect::InstallRuntime => self.start_install(),
            BrowserEffect::Send(msg) => self.send_msg(&msg),
            BrowserEffect::SetPreviewRoute { remote_port, local_port } => {
                self.set_preview_route(remote_port, local_port);
            }
            BrowserEffect::ClearPreviewRoute { remote_port } => self.clear_preview_route(remote_port),
            BrowserEffect::AllowHost { host, port } => self.allow_proxy_host(host, port),
            BrowserEffect::ClearAllowedHost { host, port } => self.clear_proxy_host(&host, port),
            _ => {}
        }
    }

    fn set_preview_route(&mut self, remote_port: u16, local_port: u16) {
        if let Some(p) = &self.agent_proxy {
            p.set_preview(remote_port, local_port);
        } else {
            self.pending_routes.push((remote_port, local_port));
        }
    }

    fn clear_preview_route(&mut self, remote_port: u16) {
        self.pending_routes.retain(|(r, _)| *r != remote_port);
        if let Some(p) = &self.agent_proxy {
            p.clear_preview(remote_port);
        }
    }

    fn allow_proxy_host(&mut self, host: String, port: u16) {
        if let Some(p) = &self.personal_proxy {
            p.allow_host(host, port);
        } else {
            self.pending_allowed_hosts.push((host, port));
        }
    }

    fn clear_proxy_host(&mut self, host: &str, port: u16) {
        let lower = crate::model::browser::proxy::canonical_host(host);
        self.pending_allowed_hosts
            .retain(|(h, p)| !(crate::model::browser::proxy::canonical_host(h) == lower && *p == port));
        if let Some(p) = &self.personal_proxy {
            p.clear_allowed_host(&lower, port);
        }
    }

    /// Clear host-side helper bookkeeping after a helper stdout EOF.
    pub fn on_helper_exited(&mut self, is_agent: bool) {
        if is_agent {
            if let Some(port) = self.agent.take().and_then(|h| h.cdp_port) {
                if let Some(p) = &self.agent_proxy {
                    p.unblock_loopback_port(port);
                }
                if let Some(p) = &self.personal_proxy {
                    p.unblock_loopback_port(port);
                }
            }
            self.agent_ids.clear();
        } else {
            self.personal = None;
        }
    }

    /// Route one [`HostMsg`] to the owning helper process (personal vs isolated Agent/Preview).
    pub fn send_msg(&mut self, msg: &HostMsg) {
        let is_agent = match msg {
            HostMsg::Create { id, profile, .. } if profile == "preview" => {
                self.agent_ids.insert(*id);
                self.ensure_agent();
                true
            }
            HostMsg::Create { .. } => {
                self.ensure_personal();
                false
            }
            HostMsg::Close { id } => self.agent_ids.remove(id),
            other => msg_browser_id(other).is_some_and(|id| self.agent_ids.contains(&id)),
        };
        if matches!(msg, HostMsg::Navigate { .. }) {
            self.sync_expiry();
        }
        let target = if is_agent { self.agent.as_mut() } else { self.personal.as_mut() };
        let Some(h) = target else { return };
        if let Ok(line) = serde_json::to_string(msg) {
            let _ = writeln!(h.stdin, "{line}");
            let _ = h.stdin.flush();
        }
    }

    /// Called when the background installer completes successfully.
    pub fn on_installed(&mut self) {
        self.installing = false;
        if let Some(h) = self.personal.take() {
            stop_helper(h.child, h.stdin);
        }
        if let Some(h) = self.agent.take() {
            stop_helper(h.child, h.stdin);
        }
        self.sync_expiry();
        self.ensure_personal();
        if self.want_agent_after_install {
            self.want_agent_after_install = false;
            self.ensure_agent();
        }
    }

    /// Clear installing flags when the background installer fails so retries work.
    pub fn on_install_failed(&mut self) {
        self.installing = false;
        self.want_agent_after_install = false;
    }

    fn sync_expiry(&self) -> crate::model::browser::manifest::ExpiryState {
        let expiry = browser_expiry(&self.app_home);
        let blocked = expiry.blocks_public();
        if let Some(p) = &self.personal_proxy {
            p.set_public_blocked(blocked);
        }
        if let Some(p) = &self.agent_proxy {
            p.set_public_blocked(blocked);
        }
        self.emit_notice(BrowserNotice::Expiry(expiry));
        expiry
    }

    fn ensure_personal(&mut self) {
        if self.installing {
            return;
        }
        if helper_alive(&mut self.personal) {
            self.sync_expiry();
            return;
        }
        let Some((bin, proxy_url)) = self.prepare_launch(false) else { return };
        let cache_dir = self.app_home.join("browser").join("profile");
        let _ = std::fs::create_dir_all(&cache_dir);
        self.emit_status(RuntimeStatus::Starting);
        self.personal = self.spawn_helper(&bin, &proxy_url, &cache_dir, None);
    }

    fn ensure_agent(&mut self) {
        if self.installing {
            self.want_agent_after_install = true;
            return;
        }
        if helper_alive(&mut self.agent) {
            self.sync_expiry();
            if let Some(port) = self.agent.as_ref().and_then(|h| h.cdp_port) {
                self.emit_notice(BrowserNotice::AgentCdpPort(Some(port)));
            }
            return;
        }
        let Some((bin, proxy_url)) = self.prepare_launch(true) else { return };
        let Some(cdp_port) = pick_free_loopback_port() else {
            self.emit_status(RuntimeStatus::Failed("could not bind loopback CDP port".into()));
            return;
        };
        if let Some(p) = &self.agent_proxy {
            p.block_loopback_port(cdp_port);
        }
        if let Some(p) = &self.personal_proxy {
            p.block_loopback_port(cdp_port);
        }
        let cache_dir = self.app_home.join("browser").join("agent-profile");
        let _ = std::fs::remove_dir_all(&cache_dir);
        let _ = std::fs::create_dir_all(&cache_dir);
        self.agent = self.spawn_helper(&bin, &proxy_url, &cache_dir, Some(cdp_port));
        if self.agent.is_some() {
            self.emit_notice(BrowserNotice::AgentCdpPort(Some(cdp_port)));
        }
    }

    fn prepare_launch(&mut self, for_agent: bool) -> Option<(PathBuf, String)> {
        let expiry = self.sync_expiry();
        let Some(bin) = find_helper_bin(&self.app_home) else {
            if auto_installs_on_demand() {
                if for_agent {
                    self.want_agent_after_install = true;
                }
                self.start_install();
            } else {
                self.emit_status(RuntimeStatus::NotInstalled);
            }
            return None;
        };
        match self.ensure_proxy(for_agent, expiry.blocks_public()) {
            Ok(url) => Some((bin, url)),
            Err(why) => {
                self.emit_status(RuntimeStatus::Failed(why));
                None
            }
        }
    }

    fn ensure_proxy(&mut self, for_agent: bool, public_blocked: bool) -> Result<String, String> {
        if for_agent { self.ensure_agent_proxy(public_blocked) } else { self.ensure_personal_proxy(public_blocked) }
    }

    fn ensure_agent_proxy(&mut self, public_blocked: bool) -> Result<String, String> {
        if self.agent_proxy.is_none() {
            let proxy = BrowserProxy::start().map_err(|e| format!("agent browser proxy: {e}"))?;
            for (r, l) in self.pending_routes.drain(..) {
                proxy.set_preview(r, l);
            }
            self.agent_proxy = Some(proxy);
        }
        Ok(self.agent_proxy.as_ref().map_or_else(String::new, |p| {
            p.set_public_blocked(public_blocked);
            p.proxy_url()
        }))
    }

    fn ensure_personal_proxy(&mut self, public_blocked: bool) -> Result<String, String> {
        if self.personal_proxy.is_none() {
            let proxy = BrowserProxy::start().map_err(|e| format!("personal browser proxy: {e}"))?;
            if let Some(port) = self.agent.as_ref().and_then(|h| h.cdp_port) {
                proxy.block_loopback_port(port);
            }
            for (h, p) in self.pending_allowed_hosts.drain(..) {
                proxy.allow_host(h, p);
            }
            self.personal_proxy = Some(proxy);
        }
        Ok(self.personal_proxy.as_ref().map_or_else(String::new, |p| {
            p.set_public_blocked(public_blocked);
            p.proxy_url()
        }))
    }

    fn spawn_helper(
        &self,
        bin: &Path,
        proxy_url: &str,
        cache_dir: &Path,
        cdp_port: Option<u16>,
    ) -> Option<RunningHelper> {
        let mut args = vec![format!("--yori-proxy={proxy_url}"), format!("--yori-cache={}", cache_dir.display())];
        if let Some(port) = cdp_port {
            args.push(format!("--yori-cdp-port={port}"));
        }
        let mut cmd = Command::new(bin);
        cmd.args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        browser_job::configure_command(&mut cmd);
        let Ok(mut child) = cmd.spawn() else {
            self.emit_status(RuntimeStatus::Failed(format!("failed to start {}", bin.display())));
            return None;
        };
        let job = browser_job::attach(&child);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return None };
        let tx = self.proxy_tx.clone();
        let is_agent = cdp_port.is_some();
        std::thread::Builder::new()
            .name("yori-browser-io".into())
            .spawn(move || read_helper_stdout(stdout, is_agent, tx))
            .ok();
        Some(RunningHelper { child, stdin, cdp_port, _job: job })
    }

    fn start_install(&mut self) {
        if self.installing {
            return;
        }
        self.installing = true;
        let app_home = self.app_home.clone();
        let tx = self.proxy_tx.clone();
        let spawned = std::thread::Builder::new().name("yori-browser-install".into()).spawn(move || {
            let tx_prog = tx.clone();
            let res = install_runtime(&app_home, |step| {
                send(
                    &tx_prog,
                    UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Runtime(RuntimeStatus::Installing(
                        step,
                    )))),
                );
            });
            match res {
                Ok(_) => send(&tx, UserEvent::Browser(BrowserHostEvent::Installed)),
                Err(err) => send(&tx, UserEvent::Browser(BrowserHostEvent::InstallFailed(err))),
            }
        });
        if let Err(err) = spawned {
            self.installing = false;
            self.want_agent_after_install = false;
            self.emit_status(RuntimeStatus::Failed(format!("could not start installer thread: {err}")));
        }
    }

    fn emit_status(&self, status: RuntimeStatus) {
        self.emit_notice(BrowserNotice::Runtime(status));
    }

    fn emit_notice(&self, notice: BrowserNotice) {
        send(&self.proxy_tx, UserEvent::Browser(BrowserHostEvent::Notice(notice)));
    }
}

/// Shutdown waits for the two helpers in sequence.
pub(super) const HELPERS_STOP_WITHIN: std::time::Duration = super::browser_shm::HELPER_STOPS_WITHIN.saturating_mul(2);

impl Drop for BrowserHost {
    fn drop(&mut self) {
        if let Some(h) = self.personal.take() {
            stop_helper(h.child, h.stdin);
        }
        if let Some(h) = self.agent.take() {
            stop_helper(h.child, h.stdin);
        }
    }
}

fn helper_alive(slot: &mut Option<RunningHelper>) -> bool {
    if let Some(h) = slot.as_mut() {
        if h.child.try_wait().ok().flatten().is_none() {
            return true;
        }
        *slot = None;
    }
    false
}
