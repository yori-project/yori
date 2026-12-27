//! Host-side lifecycle for two process-isolated `YoriBrowser` CEF 156 helpers:
//! - **Personal helper (`Browse`)**: persistent profile, `remote_debugging_port = 0` always.
//! - **Agent/Preview helper (`Agent` / `Preview`)**: wiped ephemeral profile, loopback
//!   `--yori-cdp-port=<ephemeral>` spawned only on demand.

use super::browser_install::{find_helper_bin, has_outdated_helper, install_runtime};
use super::event_loop::send;
use super::user_event::UserEvent;
use crate::model::browser::RuntimeStatus;
use crate::model::browser::protocol::{HelperMsg, HostMsg};
use crate::model::browser::proxy::BrowserProxy;
use crate::model::browser::state::{BrowserEffect, BrowserNotice};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use winit::event_loop::EventLoopProxy;

/// Event delivered from either browser helper thread to `App`.
pub enum BrowserHostEvent {
    /// Model-level runtime status, Agent CDP port, or helper protocol notice.
    Notice(BrowserNotice),
    /// Decoded BGRA8888 frame copied from POSIX SHM, ready for `Gpu::upload_surface`.
    Frame {
        /// Stable browser id.
        id: u64,
        /// Physical width.
        width: u32,
        /// Physical height.
        height: u32,
        /// BGRA8888 pixel buffer.
        bgra: Vec<u8>,
    },
    /// Helper finished installing; host should launch it now.
    Installed,
    /// Browser instance closed; release GPU texture.
    Closed(u64),
}

struct RunningHelper {
    child: Child,
    stdin: ChildStdin,
    cdp_port: Option<u16>,
}

/// Manages the local `BrowserProxy` and the two isolated `YoriBrowser` child processes.
pub struct BrowserHost {
    app_home: PathBuf,
    proxy_tx: Arc<Mutex<EventLoopProxy<UserEvent>>>,
    http_proxy: Option<BrowserProxy>,
    personal: Option<RunningHelper>,
    agent: Option<RunningHelper>,
    agent_ids: BTreeSet<u64>,
    installing: bool,
    want_agent_after_install: bool,
    pending_routes: Vec<(u16, u16)>,
}

impl BrowserHost {
    /// Create a lazy browser host (spawns nothing until a Browser pane opens).
    pub fn new(app_home: PathBuf, proxy_tx: Arc<Mutex<EventLoopProxy<UserEvent>>>) -> Self {
        Self {
            app_home,
            proxy_tx,
            http_proxy: None,
            personal: None,
            agent: None,
            agent_ids: BTreeSet::new(),
            installing: false,
            want_agent_after_install: false,
            pending_routes: Vec::new(),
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
                if let Some(p) = &self.http_proxy {
                    p.set_preview(remote_port, local_port);
                } else {
                    self.pending_routes.push((remote_port, local_port));
                }
            }
            BrowserEffect::ClearPreviewRoute { remote_port } => {
                self.pending_routes.retain(|(r, _)| *r != remote_port);
                if let Some(p) = &self.http_proxy {
                    p.clear_preview(remote_port);
                }
            }
            BrowserEffect::Reply { .. }
            | BrowserEffect::CdpHttp { .. }
            | BrowserEffect::CdpAttach { .. }
            | BrowserEffect::CdpClose { .. }
            | BrowserEffect::CdpTargetCreated { .. }
            | BrowserEffect::CdpSessionPort { .. } => {}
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
        self.ensure_personal();
        if self.want_agent_after_install {
            self.want_agent_after_install = false;
            self.ensure_agent();
        }
    }

    fn ensure_personal(&mut self) {
        if self.installing || helper_alive(&mut self.personal) {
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
        let cache_dir = self.app_home.join("browser").join("agent-profile");
        let _ = std::fs::remove_dir_all(&cache_dir);
        let _ = std::fs::create_dir_all(&cache_dir);
        self.agent = self.spawn_helper(&bin, &proxy_url, &cache_dir, Some(cdp_port));
        if self.agent.is_some() {
            self.emit_notice(BrowserNotice::AgentCdpPort(Some(cdp_port)));
        }
    }

    fn prepare_launch(&mut self, for_agent: bool) -> Option<(PathBuf, String)> {
        let Some(bin) = find_helper_bin(&self.app_home) else {
            if has_outdated_helper(&self.app_home) {
                if for_agent {
                    self.want_agent_after_install = true;
                }
                self.start_install();
            } else {
                self.emit_status(RuntimeStatus::NotInstalled);
            }
            return None;
        };
        match self.ensure_proxy() {
            Ok(url) => Some((bin, url)),
            Err(why) => {
                self.emit_status(RuntimeStatus::Failed(why));
                None
            }
        }
    }

    fn ensure_proxy(&mut self) -> Result<String, String> {
        if self.http_proxy.is_none() {
            let proxy = BrowserProxy::start().map_err(|e| format!("browser proxy: {e}"))?;
            for (r, l) in self.pending_routes.drain(..) {
                proxy.set_preview(r, l);
            }
            self.http_proxy = Some(proxy);
        }
        Ok(self.http_proxy.as_ref().map(|p| p.proxy_url()).unwrap_or_default())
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
        let spawned =
            Command::new(bin).args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let Ok(mut child) = spawned else {
            self.emit_status(RuntimeStatus::Failed(format!("failed to start {}", bin.display())));
            return None;
        };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return None };
        let tx = self.proxy_tx.clone();
        std::thread::Builder::new().name("yori-browser-io".into()).spawn(move || read_helper_stdout(stdout, tx)).ok();
        Some(RunningHelper { child, stdin, cdp_port })
    }

    fn start_install(&mut self) {
        if self.installing {
            return;
        }
        self.installing = true;
        let app_home = self.app_home.clone();
        let tx = self.proxy_tx.clone();
        std::thread::Builder::new()
            .name("yori-browser-install".into())
            .spawn(move || {
                let tx_prog = tx.clone();
                let res = install_runtime(&app_home, |step| {
                    send(
                        &tx_prog,
                        UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Runtime(
                            RuntimeStatus::Installing(step.to_string()),
                        ))),
                    );
                });
                match res {
                    Ok(_) => send(&tx, UserEvent::Browser(BrowserHostEvent::Installed)),
                    Err(err) => send(
                        &tx,
                        UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Runtime(RuntimeStatus::Failed(
                            err,
                        )))),
                    ),
                }
            })
            .ok();
    }

    fn emit_status(&self, status: RuntimeStatus) {
        self.emit_notice(BrowserNotice::Runtime(status));
    }

    fn emit_notice(&self, notice: BrowserNotice) {
        send(&self.proxy_tx, UserEvent::Browser(BrowserHostEvent::Notice(notice)));
    }
}

impl Drop for BrowserHost {
    fn drop(&mut self) {
        stop_helper(self.personal.take());
        stop_helper(self.agent.take());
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

fn stop_helper(slot: Option<RunningHelper>) {
    let Some(mut h) = slot else { return };
    let _ = writeln!(h.stdin, "{{\"op\":\"quit\"}}");
    let _ = h.stdin.flush();
    drop(h.stdin);
    for _ in 0..10 {
        if h.child.try_wait().ok().flatten().is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let _ = h.child.kill();
    let _ = h.child.wait();
}

fn pick_free_loopback_port() -> Option<u16> {
    let l = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    let port = l.local_addr().ok()?.port();
    drop(l);
    Some(port)
}

fn msg_browser_id(msg: &HostMsg) -> Option<u64> {
    match msg {
        HostMsg::Create { id, .. }
        | HostMsg::Navigate { id, .. }
        | HostMsg::Reload { id }
        | HostMsg::Back { id }
        | HostMsg::Forward { id }
        | HostMsg::Resize { id, .. }
        | HostMsg::Focus { id, .. }
        | HostMsg::MouseMove { id, .. }
        | HostMsg::MouseButton { id, .. }
        | HostMsg::MouseWheel { id, .. }
        | HostMsg::Key { id, .. }
        | HostMsg::Edit { id, .. }
        | HostMsg::ImeCommit { id, .. }
        | HostMsg::Close { id } => Some(*id),
        HostMsg::Quit => None,
    }
}

fn read_helper_stdout(stdout: std::process::ChildStdout, tx: Arc<Mutex<EventLoopProxy<UserEvent>>>) {
    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<HelperMsg>(&line) else { continue };
        match &msg {
            HelperMsg::Frame { id, width, height, shm, .. } => {
                if let Some(bgra) = read_posix_shm(shm, *width, *height) {
                    send(
                        &tx,
                        UserEvent::Browser(BrowserHostEvent::Frame { id: *id, width: *width, height: *height, bgra }),
                    );
                }
                send(&tx, UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Helper(msg))));
            }
            HelperMsg::Closed { id } => {
                let id = *id;
                send(&tx, UserEvent::Browser(BrowserHostEvent::Closed(id)));
                send(&tx, UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Helper(msg))));
            }
            _ => {
                send(&tx, UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Helper(msg))));
            }
        }
    }
}

#[cfg(unix)]
fn read_posix_shm(name: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    use std::ffi::CString;
    let byte_len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if byte_len == 0 || byte_len > 64 * 1024 * 1024 {
        return None;
    }
    let cname = CString::new(name).ok()?;
    // SAFETY: `cname` is a valid NUL-terminated POSIX shm name; fd is closed before return,
    // and the mmap region is unmapped after copying `byte_len` bytes.
    unsafe {
        let fd = libc::shm_open(cname.as_ptr(), libc::O_RDONLY, 0);
        if fd < 0 {
            return None;
        }
        let ptr = libc::mmap(std::ptr::null_mut(), byte_len, libc::PROT_READ, libc::MAP_SHARED, fd, 0);
        libc::close(fd);
        if ptr == libc::MAP_FAILED || ptr.is_null() {
            return None;
        }
        let slice = std::slice::from_raw_parts(ptr as *const u8, byte_len);
        let out = slice.to_vec();
        libc::munmap(ptr, byte_len);
        Some(out)
    }
}

#[cfg(not(unix))]
fn read_posix_shm(_name: &str, _width: u32, _height: u32) -> Option<Vec<u8>> {
    None
}
