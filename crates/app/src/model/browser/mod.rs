//! Embedded Browser panel model (Gate M8g, D37, D38): device-local browser
//! panes that live as tabs or split beside terminals, without touching daemon
//! `Structure`, solo `CNode`, or shared session layouts.

pub mod agent;
pub mod placement;
pub mod protocol;
pub mod proxy;
pub mod state;
pub mod tailremote;
#[cfg(test)]
mod tests;

use super::layout::{Axis, PaneId, TabId};
use super::machines::{MachineId, Place};
use agent::AgentConsent;
use std::fmt;
use tailremote::RemoteDesktopStatus;
use yori_client::SessionId;

/// Stable identity of one device-local browser pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BrowserId(pub u64);

impl fmt::Display for BrowserId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:016x}", self.0)
    }
}

impl BrowserId {
    /// Parse `#00000000000000f1` back to a [`BrowserId`].
    pub fn parse(text: &str) -> Option<BrowserId> {
        let hex = text.strip_prefix('#')?;
        u64::from_str_radix(hex, 16).ok().map(BrowserId)
    }
}

/// Whether this pane is a general Workspace Browser or a port Preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserMode {
    /// Full URL bar, isolated saved Yori profile.
    Browse,
    /// Ephemeral per-machine profile locked to one detected port (forwarded
    /// through the app-side proxy so `localhost:<remote_port>` stays intact).
    Preview {
        /// Machine running the dev server.
        machine: MachineId,
        /// Listening port on that machine.
        remote_port: u16,
        /// Local loopback port (direct if local, else assigned by `yori forward`).
        local_port: Option<u16>,
        /// Path inside the preview origin.
        path: String,
    },
    /// Ephemeral throwaway profile opened by an agent in a solo session.
    /// Never saved to `layout.json` and isolated from `Browse` cookies/storage.
    Agent {
        /// Machine the owning solo session runs on.
        machine: MachineId,
        /// Owning solo session id.
        session: SessionId,
    },
    /// Frameless remote-desktop viewer powered by the user's TailRemote host
    /// on `machine`. Uses the personal helper (never exposed to agents).
    RemoteDesktop {
        /// Machine whose desktop is being viewed.
        machine: MachineId,
        /// Current TailRemote probe / connection state.
        status: RemoteDesktopStatus,
        /// Monotonic probe generation so stale async probe results are ignored.
        probe_gen: u64,
        /// Currently allowlisted `(canonical_host, port)` on the personal proxy.
        authorized: Option<(String, u16)>,
    },
}

/// Lifecycle state of the out-of-process `yori-browser` runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeStatus {
    /// Runtime not yet installed on this device.
    NotInstalled,
    /// Runtime download / setup in progress.
    Installing(String),
    /// Helper process starting up.
    Starting,
    /// Helper ready and rendering frames.
    Ready,
    /// Helper crashed or failed to start.
    Failed(String),
}

/// Where a browser pane sits in this device's layout.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserPlace {
    /// Its own tab in the strip (optionally grouped with a session's place).
    Tab {
        /// Session group to sit beside, if opened from one.
        place: Option<Place>,
        /// App-local tab id when shown as a standalone tab.
        tab: TabId,
    },
    /// Split beside an anchor pane inside an existing tab.
    Beside {
        /// Anchor pane (a terminal or another browser pane).
        anchor: PaneId,
        /// Split direction.
        axis: Axis,
        /// First part's share (0.15..=0.85).
        ratio: f32,
    },
}

/// One open browser pane in `Workspace`.
#[derive(Debug, Clone)]
pub struct BrowserPane {
    /// Stable browser id (also used on the `yori-browser` IPC protocol).
    pub id: BrowserId,
    /// App-local pane id in the window's `Layout`.
    pub pane: PaneId,
    /// Where it sits (standalone tab or split beside another pane).
    pub place: BrowserPlace,
    /// Browse vs Preview mode.
    pub mode: BrowserMode,
    /// Current loaded URL.
    pub url: String,
    /// Editable address bar text.
    pub address: String,
    /// True while the user is typing in the address bar.
    pub editing_address: bool,
    /// True when the entire address bar text is selected (replaced on next edit).
    pub address_selected: bool,
    /// Page title reported by Chromium.
    pub title: String,
    /// True while navigating.
    pub loading: bool,
    /// Back history available.
    pub can_back: bool,
    /// Forward history available.
    pub can_forward: bool,
    /// Helper runtime state.
    pub status: RuntimeStatus,
    /// Last received frame generation.
    pub frame_seq: u64,
    /// Last received frame physical dimensions.
    pub frame_size: (u32, u32),
    /// Ephemeral agent consent and live presence state (never on `Browse`).
    pub agent: AgentConsent,
}

impl BrowserPane {
    /// Label shown in the tab strip and pane bar.
    pub fn display_title(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.clone();
        }
        match &self.mode {
            BrowserMode::Preview { remote_port, .. } => format!("Preview :{remote_port}"),
            BrowserMode::RemoteDesktop { .. } => "Remote Desktop".to_string(),
            BrowserMode::Agent { .. } => {
                if self.url == "about:blank" || self.url.is_empty() {
                    "Agent Browser".to_string()
                } else {
                    url::Url::parse(&self.url)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or_else(|| self.url.clone())
                }
            }
            BrowserMode::Browse => {
                if self.url == "about:blank" || self.url.is_empty() {
                    "Browser".to_string()
                } else {
                    url::Url::parse(&self.url)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or_else(|| self.url.clone())
                }
            }
        }
    }

    /// Profile kind passed to `yori-browser`.
    pub fn profile_kind(&self) -> &'static str {
        match self.mode {
            BrowserMode::Preview { .. } | BrowserMode::Agent { .. } => "preview",
            BrowserMode::Browse | BrowserMode::RemoteDesktop { .. } => "browse",
        }
    }

    /// Whether this pane runs inside the dedicated agent/preview helper process.
    pub fn uses_agent_helper(&self) -> bool {
        self.profile_kind() == "preview"
    }
}

/// Clickable controls inside a Browser pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Navigate back.
    Back(PaneId),
    /// Navigate forward.
    Forward(PaneId),
    /// Reload page.
    Reload(PaneId),
    /// Focus/edit address bar.
    Address(PaneId),
    /// Open current URL in system browser.
    OpenExternal(PaneId),
    /// Close this browser pane.
    Close(PaneId),
    /// Install or retry the browser runtime.
    Install(PaneId),
    /// The rendered web page viewport.
    Viewport(PaneId),
    /// Approve an agent's consent request on this pane.
    AgentAllow(PaneId),
    /// Deny an agent's consent request on this pane.
    AgentDeny(PaneId),
    /// Immediately revoke live agent control on this pane.
    AgentStop(PaneId),
    /// Start TailRemote on the remote machine and connect.
    RemoteDesktopStart(PaneId),
    /// Re-probe TailRemote on the remote machine.
    RemoteDesktopRetry(PaneId),
    /// Ask to install TailRemote in a visible terminal on the target machine.
    RemoteDesktopInstall(PaneId),
    /// Open the upstream TailRemote GitHub repository in the system browser.
    RemoteDesktopDocs(PaneId),
}

/// Whether `raw` uses a scheme permitted in Yori Browser panes.
pub fn url_allowed(raw: &str) -> bool {
    if raw == "about:blank" {
        return true;
    }
    let Ok(parsed) = url::Url::parse(raw) else { return false };
    matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some()
}

/// Normalise user address-bar input into an allowed URL, or `None` if forbidden.
pub fn normalise_address(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed == "about:blank" {
        return Some("about:blank".to_string());
    }
    if trimmed.contains("://") || trimmed.contains(':') && !looks_like_host_port(trimmed) {
        return url_allowed(trimmed).then(|| trimmed.to_string());
    }
    let scheme = if trimmed.starts_with("localhost") || trimmed.starts_with("127.0.0.1") || trimmed.starts_with("[::1]")
    {
        "http://"
    } else {
        "https://"
    };
    let candidate = format!("{scheme}{trimmed}");
    url_allowed(&candidate).then_some(candidate)
}

fn looks_like_host_port(s: &str) -> bool {
    let host_part = s.split('/').next().unwrap_or(s);
    if let Some((host, port)) = host_part.rsplit_once(':') {
        !host.is_empty() && !host.contains(' ') && port.parse::<u16>().is_ok()
    } else {
        false
    }
}

/// Strip query string and fragment before saving a Browse URL to `layout.json`.
pub fn strip_query_for_save(raw: &str) -> String {
    if raw == "about:blank" {
        return raw.to_string();
    }
    let Ok(mut parsed) = url::Url::parse(raw) else { return "about:blank".to_string() };
    if !matches!(parsed.scheme(), "http" | "https") {
        return "about:blank".to_string();
    }
    parsed.set_query(None);
    parsed.set_fragment(None);
    parsed.to_string()
}
