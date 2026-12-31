//! Workspace-owned browser state, effects, notices, and device-local
//! persistence records (`window-state.json`).

use super::agent::PendingAsk;
use super::manifest::ExpiryState;
use super::placement::BesideOverlay;
use super::protocol::{HelperMsg, HostMsg};
use super::tailremote::RemoteDesktopStatus;
use super::{BrowserId, BrowserPane, BrowserPlace, BrowserTab, RuntimeStatus};
use crate::model::layout::{PaneId, TabId};
use crate::model::machines::MachineId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use yori_client::{BrowserReply, SessionId};
use yori_proto::keeping::OtherKeys;

/// Device-local saved browser entry written to `window-state.json` (`required: []`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBrowser {
    /// Stable browser id (`#0000000000000001`).
    pub id: String,
    /// `"browse"` or `"preview"`.
    pub mode: String,
    /// Saved URL (query/fragment stripped for `"browse"`, path for `"preview"`).
    pub url: String,
    /// Machine id for `"preview"` or grouped tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// Session id when grouped with a session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Listening port on `machine` when `mode == "preview"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Window id when reopened into a specific window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    /// Saved tab URLs when a `Browse` pane has multiple tabs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<String>,
    /// Active tab index within `tabs` (defaults to 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_tab: Option<usize>,
    /// Keys written by a newer release, carried forward unchanged.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// Action the model asks the browser host (`ui`) or CDP bridge (`bridge`) to perform.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserEffect {
    /// Start the personal `YoriBrowser` helper if installed (else report `NotInstalled`).
    EnsureRuntime,
    /// Start the process-isolated Agent/Preview `YoriBrowser` helper with loopback CDP.
    EnsureAgentRuntime,
    /// Run the 1-click runtime installer and then start the helper.
    InstallRuntime,
    /// Send one protocol command to the matching helper process.
    Send(HostMsg),
    /// Register a Preview proxy route `localhost:<remote_port>` -> `127.0.0.1:<local_port>`.
    SetPreviewRoute {
        /// Port on the remote (or local) machine.
        remote_port: u16,
        /// Local loopback port (forwarded or direct).
        local_port: u16,
    },
    /// Remove a Preview proxy route when the last preview of that port closes.
    ClearPreviewRoute {
        /// Port on the remote (or local) machine.
        remote_port: u16,
    },
    /// Allow connecting to an explicitly authorized `(host, port)` through `BrowserProxy`
    /// (used for TailRemote viewer endpoints on Tailscale).
    AllowHost {
        /// Lowercase hostname.
        host: String,
        /// Target TCP port.
        port: u16,
    },
    /// Remove a previously allowed `(host, port)` once no Remote Desktop pane uses it.
    ClearAllowedHost {
        /// Lowercase hostname.
        host: String,
        /// Target TCP port.
        port: u16,
    },
    /// Probe (or start and probe) `tailremote` on `machine` via `Exec` for `pane`.
    ProbeTailRemote {
        /// Target Remote Desktop pane waiting on the result.
        pane: PaneId,
        /// Machine to query.
        machine: MachineId,
        /// True to run `tailremote start` before querying status.
        start: bool,
        /// Probe generation to reject stale replies.
        probe_gen: u64,
    },
    /// Send a control reply back to the calling daemon via `Bridge`.
    Reply {
        /// Machine whose daemon forwarded the call.
        machine: MachineId,
        /// Broker-assigned call id.
        call_id: u64,
        /// Reply payload.
        reply: BrowserReply,
    },
    /// Fetch `/json/*` from the isolated Agent helper on loopback and answer `call_id`.
    CdpHttp {
        /// Machine whose daemon forwarded the call.
        machine: MachineId,
        /// Broker-assigned call id.
        call_id: u64,
        /// Isolated Agent helper loopback CDP port.
        port: u16,
        /// HTTP path (e.g. `/json/version`, `/json/list`).
        path: String,
        /// When `Some(url)`, wait for `/json/version` to come up and reply `{ cdp_port, ws_path, url }`.
        open_url: Option<String>,
    },
    /// Attach streaming CDP tunnel `cdp_id` to the isolated Agent helper WebSocket.
    CdpAttach {
        /// Machine whose daemon owns `cdp_id`.
        machine: MachineId,
        /// Broker-assigned stream id.
        cdp_id: u64,
        /// Isolated Agent helper loopback CDP port.
        port: u16,
        /// DevTools WebSocket path (`/devtools/...`).
        path: String,
    },
    /// Tear down streaming CDP tunnel `cdp_id` immediately (on Stop or pane close).
    CdpClose {
        /// Machine whose daemon owns `cdp_id`.
        machine: MachineId,
        /// Broker-assigned stream id.
        cdp_id: u64,
        /// Close reason sent to the agent.
        reason: String,
    },
    /// Poll `/json/list` on `port` for a newly created OSR Agent pane target and
    /// answer `Target.createTarget` (`req_id`) on `cdp_id`.
    CdpTargetCreated {
        /// Machine whose daemon owns `cdp_id`.
        machine: MachineId,
        /// Broker-assigned stream id.
        cdp_id: u64,
        /// JSON-RPC request id from `Target.createTarget`.
        req_id: u64,
        /// Isolated Agent helper loopback CDP port.
        port: u16,
        /// Target IDs already known before creating the pane.
        before_ids: Vec<String>,
    },
    /// Publish (or clear) the consented Agent CDP port for `(machine, session)` on
    /// the async bridge thread so subsequent CDP WebSockets & `/json/*` skip the UI loop.
    CdpSessionPort {
        /// Machine owning the solo session.
        machine: MachineId,
        /// Solo session id.
        session: SessionId,
        /// `Some(port)` while consented and running; `None` when revoked.
        port: Option<u16>,
    },
}

impl BrowserEffect {
    /// True when this effect is carried out by the async `Bridge` thread rather than `BrowserHost`.
    pub fn is_bridge_effect(&self) -> bool {
        matches!(
            self,
            BrowserEffect::Reply { .. }
                | BrowserEffect::CdpHttp { .. }
                | BrowserEffect::CdpAttach { .. }
                | BrowserEffect::CdpClose { .. }
                | BrowserEffect::CdpTargetCreated { .. }
                | BrowserEffect::CdpSessionPort { .. }
                | BrowserEffect::ProbeTailRemote { .. }
        )
    }
}

/// Event delivered from the browser host or bridge back into the model.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserNotice {
    /// Runtime lifecycle state changed.
    Runtime(RuntimeStatus),
    /// Runtime expiry status updated (Q5).
    Expiry(ExpiryState),
    /// Isolated Agent/Preview helper started with loopback CDP listening on `port`.
    AgentCdpPort(Option<u16>),
    /// Protocol event emitted by either `YoriBrowser` helper.
    Helper(HelperMsg),
    /// Result of probing or starting TailRemote on a remote machine.
    RemoteDesktop {
        /// Target Remote Desktop pane.
        pane: PaneId,
        /// Generation of the probe that produced `status`.
        probe_gen: u64,
        /// Updated TailRemote status.
        status: RemoteDesktopStatus,
    },
    /// A `YoriBrowser` helper process exited (EOF on stdout).
    HelperExited {
        /// True when the isolated Agent/Preview helper exited.
        is_agent: bool,
    },
}

/// Address bar edit action routed from keyboard / clipboard events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressEdit {
    /// Focus address bar and select all text.
    Focus,
    /// Select all text in the address bar.
    SelectAll,
    /// Clear the address bar text while staying in edit mode.
    Clear,
    /// Insert UTF-8 text (typing or paste).
    Insert(String),
    /// Delete last character.
    Backspace,
    /// Navigate to current address bar contents.
    Submit,
    /// Cancel editing and restore current URL.
    Cancel,
}

/// All device-local browser panes held by `Workspace`.
#[derive(Debug, Clone)]
pub struct BrowserState {
    /// Open browser panes keyed by app-local `PaneId`.
    pub panes: BTreeMap<PaneId, BrowserPane>,
    /// Creation order of browser panes.
    pub order: Vec<PaneId>,
    /// Current runtime lifecycle state shared by all browser panes.
    pub runtime: RuntimeStatus,
    /// Current expiry status of the installed browser runtime (Q5).
    pub expiry: ExpiryState,
    /// Monotonic counter for assigning [`BrowserId`].
    pub next_id: u64,
    /// Last viewport `(width, height, scale_x100)` sent per browser tab id.
    pub last_sent_size: BTreeMap<BrowserId, (u32, u32, u32)>,
    /// Browsers that have already been sent `HostMsg::Create` to their helper.
    pub created: BTreeSet<BrowserId>,
    /// Current display scale factor reported by `ui` (defaults to 1.0).
    pub scale: f32,
    /// Preview browser panes waiting on a `yori forward` to open.
    pub pending_previews: BTreeMap<(MachineId, u16), Vec<PaneId>>,
    /// Ephemeral loopback CDP port of the process-isolated Agent/Preview helper.
    pub agent_cdp_port: Option<u16>,
    /// Approved `cdp_open` asks waiting for `agent_cdp_port` to become ready.
    pub pending_cdp_opens: Vec<PendingAsk>,
    /// Live CDP tunnels keyed by `(machine, cdp_id)` -> owning solo session.
    pub active_cdp_streams: BTreeMap<(MachineId, u64), SessionId>,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            panes: BTreeMap::new(),
            order: Vec::new(),
            runtime: RuntimeStatus::Starting,
            expiry: ExpiryState::Fresh,
            next_id: 1,
            last_sent_size: BTreeMap::new(),
            created: BTreeSet::new(),
            scale: 1.0,
            pending_previews: BTreeMap::new(),
            agent_cdp_port: None,
            pending_cdp_opens: Vec::new(),
            active_cdp_streams: BTreeMap::new(),
        }
    }
}

impl BrowserState {
    /// Allocate the next monotonic [`BrowserId`].
    pub fn alloc_id(&mut self) -> BrowserId {
        let id = BrowserId(self.next_id);
        self.next_id += 1;
        id
    }

    /// True when `pane` is a browser pane.
    pub fn contains(&self, pane: PaneId) -> bool {
        self.panes.contains_key(&pane)
    }

    /// Find the browser pane that owns protocol [`BrowserId`] (any tab inside it).
    pub fn pane_for_id(&self, id: BrowserId) -> Option<PaneId> {
        self.panes.values().find(|b| b.id == id || b.tabs.iter().any(|t| t.id == id)).map(|b| b.pane)
    }

    /// Mutable lookup for a specific [`BrowserTab`] across all panes by its protocol [`BrowserId`].
    pub fn tab_by_id_mut(&mut self, id: BrowserId) -> Option<&mut BrowserTab> {
        self.panes.values_mut().find_map(|b| b.tab_by_id_mut(id))
    }

    /// Mutable lookup by pane or tab protocol [`BrowserId`].
    pub fn get_by_id_mut(&mut self, id: BrowserId) -> Option<&mut BrowserPane> {
        self.panes.values_mut().find(|b| b.id == id || b.tabs.iter().any(|t| t.id == id))
    }

    /// Find a standalone browser tab by its [`TabId`].
    pub fn by_tab(&self, tab: TabId) -> Option<&BrowserPane> {
        self.panes.values().find(|b| matches!(b.place, BrowserPlace::Tab { tab: t, .. } if t == tab))
    }

    /// Collect all `Beside` overlays in creation order.
    pub fn beside_overlays(&self) -> Vec<BesideOverlay> {
        self.order
            .iter()
            .filter_map(|p| self.panes.get(p))
            .filter_map(|b| match b.place {
                BrowserPlace::Beside { anchor, axis, ratio } => {
                    Some(BesideOverlay { id: b.id, pane: b.pane, anchor, axis, ratio })
                }
                BrowserPlace::Tab { .. } => None,
            })
            .collect()
    }
}
