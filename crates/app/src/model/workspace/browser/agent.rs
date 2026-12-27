//! Workspace-level cross-machine Browser Agent consent and isolated CDP
//! session lifecycle (Gate M8g, T8g.3).
//!
//! Safety invariants enforced here:
//! - `BrowserMode::Browse` (personal profile) runs in a separate OS helper process
//!   with `remote_debugging_port = 0` and is NEVER exposed to CDP.
//! - Shared sessions are refused at both daemon and app layers.
//! - Opening CDP requires explicit human `Allow` on an Agent/Preview pane; clicking
//!   `Stop` or closing the last allowed pane immediately tears down all active CDP
//!   tunnels and the daemon's session loopback listener.

use super::agent_open::{requested_open_port, requested_open_url, validate_open_params};
use crate::model::browser::agent::{AgentConsent, NewPageRequest, PendingAsk, err_reply};
use crate::model::browser::state::BrowserEffect;
use crate::model::browser::{BrowserMode, BrowserPane, normalise_address};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::{Effect, Workspace};
use serde_json::Value;
use yori_client::{BrowserAsk, BrowserCdpOpen, BrowserReply, SessionId};

impl Workspace {
    /// Handle one control call (`cdp_open` or `cdp_http`) forwarded by an owned daemon.
    pub fn on_browser_ask(&mut self, machine: MachineId, ask: BrowserAsk) {
        let session = SessionId::new(yori_proto::id_address(ask.session));
        if self.session_is_shared(&machine, &session) {
            self.reply_browser_agent(machine, ask.call_id, err_reply("browser CDP requires a solo session"));
            return;
        }
        match ask.action.as_str() {
            "cdp_open" => self.handle_cdp_open(machine, session, ask),
            "cdp_http" => self.handle_cdp_http(machine, session, ask),
            other => {
                self.reply_browser_agent(
                    machine,
                    ask.call_id,
                    err_reply(format!("unsupported browser action {other}")),
                );
            }
        }
    }

    /// Handle a streaming CDP WebSocket open request from `yori browser cdp`.
    pub fn on_browser_cdp_open(&mut self, machine: MachineId, open: BrowserCdpOpen) {
        let session = SessionId::new(yori_proto::id_address(open.session));
        let allowed = !self.session_is_shared(&machine, &session) && self.has_allowed_pane(&machine, &session);
        let Some(port) = self.browsers.agent_cdp_port.filter(|_| allowed) else {
            self.effects.push(Effect::Browser(BrowserEffect::CdpClose {
                machine,
                cdp_id: open.cdp_id,
                reason: "consent required or Agent browser not ready".into(),
            }));
            return;
        };
        self.browsers.active_cdp_streams.insert((machine.clone(), open.cdp_id), session);
        self.effects.push(Effect::Browser(BrowserEffect::CdpAttach {
            machine,
            cdp_id: open.cdp_id,
            port,
            path: open.path,
        }));
    }

    /// Remove a CDP stream when its remote peer closes it.
    pub fn on_browser_cdp_closed(&mut self, machine: MachineId, cdp_id: u64) {
        self.browsers.active_cdp_streams.remove(&(machine, cdp_id));
    }

    /// Handle an intercepted `Target.createTarget` from `chrome-devtools-mcp` by
    /// adding a tab to an existing allowed Agent pane (or creating one) and polling
    /// for its CEF target id.
    pub fn on_browser_cdp_new_page(&mut self, req: NewPageRequest) {
        let Some(session) = self.browsers.active_cdp_streams.get(&(req.machine.clone(), req.cdp_id)).cloned() else {
            return;
        };
        let Some(port) = self.browsers.agent_cdp_port else { return };
        let safe_url = normalise_address(&req.url).unwrap_or_else(|| "about:blank".into());
        if let Some(pane) = self.find_allowed_agent_pane(&req.machine, &session) {
            self.add_browser_tab(pane, Some(safe_url), false);
        } else {
            let pane = self.create_agent_pane(&req.machine, &session, "", safe_url);
            if let Some(b) = self.browsers.panes.get_mut(&pane) {
                b.agent = AgentConsent::Allowed { machine: req.machine.clone(), session };
            }
        }
        self.sync_browser_sizes();
        self.effects.push(Effect::Browser(BrowserEffect::CdpTargetCreated {
            machine: req.machine,
            cdp_id: req.cdp_id,
            req_id: req.req_id,
            port,
            before_ids: req.before_ids,
        }));
    }

    /// Record the isolated Agent helper's loopback CDP port and flush approved `cdp_open` asks.
    pub(super) fn on_agent_cdp_port(&mut self, port: Option<u16>) {
        self.browsers.agent_cdp_port = port;
        let Some(port) = port else { return };
        let allowed_sessions: Vec<(MachineId, SessionId)> = self
            .browsers
            .panes
            .values()
            .filter_map(|b| match &b.agent {
                AgentConsent::Allowed { machine, session } => Some((machine.clone(), session.clone())),
                _ => None,
            })
            .collect();
        for (machine, session) in allowed_sessions {
            self.effects.push(Effect::Browser(BrowserEffect::CdpSessionPort { machine, session, port: Some(port) }));
        }
        let pending = std::mem::take(&mut self.browsers.pending_cdp_opens);
        for item in pending {
            let url = requested_open_url(&item.ask.params_json).unwrap_or_default();
            self.effects.push(Effect::Browser(BrowserEffect::CdpHttp {
                machine: item.machine,
                call_id: item.ask.call_id,
                port,
                path: "/json/version".into(),
                open_url: Some(url),
            }));
        }
    }

    /// Approve pending agent consent on `pane`, start the isolated Agent helper, and answer queued asks.
    pub(super) fn browser_agent_allow(&mut self, pane: PaneId) {
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return };
        let AgentConsent::Pending { machine, session, queue, .. } = std::mem::take(&mut b.agent) else {
            return;
        };
        b.agent = AgentConsent::Allowed { machine: machine.clone(), session: session.clone() };
        if let Some(port) = self.browsers.agent_cdp_port {
            self.effects.push(Effect::Browser(BrowserEffect::CdpSessionPort { machine, session, port: Some(port) }));
        }
        self.effects.push(Effect::Browser(BrowserEffect::EnsureAgentRuntime));
        self.sync_browser_sizes();
        self.version += 1;
        for pending in queue {
            self.apply_approved_open_url(pane, &pending.ask.params_json);
            self.dispatch_cdp_open_ready(pending);
        }
    }

    /// Deny pending agent consent on `pane`, rejecting queued asks and closing newly spawned panes.
    pub(super) fn browser_agent_deny(&mut self, pane: PaneId) {
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return };
        let AgentConsent::Pending { created_for_ask, queue, .. } = std::mem::take(&mut b.agent) else {
            return;
        };
        for pending in queue {
            self.reply_browser_agent(pending.machine, pending.ask.call_id, err_reply("denied by user"));
        }
        if created_for_ask {
            self.close_browser(pane);
        } else {
            self.version += 1;
        }
    }

    /// Immediately revoke live agent consent on `pane` and tear down all active CDP streams for its session.
    pub(super) fn browser_agent_stop(&mut self, pane: PaneId) {
        let Some(b) = self.browsers.panes.get_mut(&pane) else { return };
        let old = std::mem::take(&mut b.agent);
        match old {
            AgentConsent::Pending { queue, .. } => {
                for p in queue {
                    self.reply_browser_agent(p.machine, p.ask.call_id, err_reply("stopped by user"));
                }
            }
            AgentConsent::Allowed { machine, session } => {
                self.close_session_cdp_streams(&machine, &session, "stopped by user");
            }
            AgentConsent::None => {}
        }
        self.version += 1;
    }

    /// Clean up pending consent and tear down CDP streams if this was the last allowed pane.
    pub(super) fn cancel_browser_agent(&mut self, removed: &BrowserPane, reason: &str) {
        match &removed.agent {
            AgentConsent::Pending { queue, .. } => {
                for p in queue {
                    self.reply_browser_agent(p.machine.clone(), p.ask.call_id, err_reply(reason));
                }
            }
            AgentConsent::Allowed { machine, session } => {
                if !self.has_allowed_pane(machine, session) {
                    self.close_session_cdp_streams(machine, session, reason);
                }
            }
            AgentConsent::None => {}
        }
    }

    fn handle_cdp_open(&mut self, machine: MachineId, session: SessionId, ask: BrowserAsk) {
        if let Err(why) = validate_open_params(&ask.params_json) {
            self.reply_browser_agent(machine, ask.call_id, err_reply(why));
            return;
        }
        if let Some(port) = requested_open_port(&ask.params_json) {
            let target = self.ensure_agent_preview_pane(&machine, &session, &ask.caller_terminal, port);
            self.route_open_on_pane(target, (machine, session), ask);
            return;
        }
        if let Some(allowed_pane) = self.find_allowed_pane(&machine, &session) {
            self.apply_approved_open_url(allowed_pane, &ask.params_json);
            self.dispatch_cdp_open_ready(PendingAsk { machine, ask });
            return;
        }
        let target = match self.find_accessible_pane(&machine, &session) {
            Some(p) => (p, false),
            None => (self.create_agent_pane(&machine, &session, &ask.caller_terminal, "about:blank".into()), true),
        };
        self.route_open_on_pane(target, (machine, session), ask);
    }

    fn route_open_on_pane(&mut self, target: (PaneId, bool), place: (MachineId, SessionId), ask: BrowserAsk) {
        let (pane, created) = target;
        let (machine, session) = place;
        if self.browsers.panes.get(&pane).is_some_and(|b| b.agent.allows(&machine, &session)) {
            self.apply_approved_open_url(pane, &ask.params_json);
            self.dispatch_cdp_open_ready(PendingAsk { machine, ask });
            return;
        }
        let caller =
            if ask.caller_terminal.is_empty() { session.as_str().to_string() } else { ask.caller_terminal.clone() };
        let pending = PendingAsk { machine: machine.clone(), ask };
        if let Some(b) = self.browsers.panes.get_mut(&pane) {
            match &mut b.agent {
                AgentConsent::Pending { queue, .. } => queue.push(pending),
                slot => {
                    *slot = AgentConsent::Pending {
                        machine,
                        session,
                        caller_terminal: caller,
                        created_for_ask: created,
                        queue: vec![pending],
                    };
                }
            }
        }
        self.layout.focus(pane);
        self.version += 1;
    }

    fn handle_cdp_http(&mut self, machine: MachineId, session: SessionId, ask: BrowserAsk) {
        if !self.has_allowed_pane(&machine, &session) {
            self.reply_browser_agent(machine, ask.call_id, err_reply("browser consent revoked or not granted"));
            return;
        }
        let Some(port) = self.browsers.agent_cdp_port else {
            self.reply_browser_agent(machine, ask.call_id, err_reply("isolated Agent browser is not running"));
            return;
        };
        let path = serde_json::from_str::<Value>(&ask.params_json)
            .ok()
            .and_then(|v| v.get("path").and_then(Value::as_str).map(str::to_string))
            .filter(|p| p.starts_with("/json"))
            .unwrap_or_else(|| "/json/version".into());
        self.effects.push(Effect::Browser(BrowserEffect::CdpHttp {
            machine,
            call_id: ask.call_id,
            port,
            path,
            open_url: None,
        }));
    }

    fn dispatch_cdp_open_ready(&mut self, pending: PendingAsk) {
        let url = requested_open_url(&pending.ask.params_json).unwrap_or_default();
        if let Some(port) = self.browsers.agent_cdp_port {
            self.effects.push(Effect::Browser(BrowserEffect::CdpHttp {
                machine: pending.machine,
                call_id: pending.ask.call_id,
                port,
                path: "/json/version".into(),
                open_url: Some(url),
            }));
        } else {
            self.browsers.pending_cdp_opens.push(pending);
            self.effects.push(Effect::Browser(BrowserEffect::EnsureAgentRuntime));
        }
    }

    fn close_session_cdp_streams(&mut self, machine: &MachineId, session: &SessionId, reason: &str) {
        let drop_ids: Vec<u64> = self
            .browsers
            .active_cdp_streams
            .iter()
            .filter(|((m, _), s)| m == machine && *s == session)
            .map(|((_, id), _)| *id)
            .collect();
        for cdp_id in drop_ids {
            self.browsers.active_cdp_streams.remove(&(machine.clone(), cdp_id));
            self.effects.push(Effect::Browser(BrowserEffect::CdpClose {
                machine: machine.clone(),
                cdp_id,
                reason: reason.to_string(),
            }));
        }
        // Clear the bridge fast-path port and notify daemon to tear down its loopback listener.
        self.effects.push(Effect::Browser(BrowserEffect::CdpSessionPort {
            machine: machine.clone(),
            session: session.clone(),
            port: None,
        }));
        self.effects.push(Effect::Browser(BrowserEffect::CdpClose {
            machine: machine.clone(),
            cdp_id: 0,
            reason: format!("session:{}", session.as_str()),
        }));
        let mut keep = Vec::new();
        for item in std::mem::take(&mut self.browsers.pending_cdp_opens) {
            let sid = SessionId::new(yori_proto::id_address(item.ask.session));
            if item.machine == *machine && sid == *session {
                self.reply_browser_agent(item.machine, item.ask.call_id, err_reply(reason));
            } else {
                keep.push(item);
            }
        }
        self.browsers.pending_cdp_opens = keep;
    }

    fn has_allowed_pane(&self, machine: &MachineId, session: &SessionId) -> bool {
        self.find_allowed_pane(machine, session).is_some()
    }

    fn find_allowed_agent_pane(&self, machine: &MachineId, session: &SessionId) -> Option<PaneId> {
        self.browsers
            .order
            .iter()
            .rev()
            .filter_map(|p| self.browsers.panes.get(p))
            .find(|b| {
                matches!(&b.mode, BrowserMode::Agent { machine: m, session: s } if m == machine && s == session)
                    && b.agent.allows(machine, session)
            })
            .map(|b| b.pane)
    }

    fn find_allowed_pane(&self, machine: &MachineId, session: &SessionId) -> Option<PaneId> {
        self.browsers
            .order
            .iter()
            .rev()
            .filter_map(|p| self.browsers.panes.get(p))
            .find(|b| pane_accessible_to(b, machine, session) && b.agent.allows(machine, session))
            .map(|b| b.pane)
    }

    fn find_accessible_pane(&self, machine: &MachineId, session: &SessionId) -> Option<PaneId> {
        self.browsers
            .order
            .iter()
            .rev()
            .filter_map(|p| self.browsers.panes.get(p))
            .find(|b| pane_accessible_to(b, machine, session))
            .map(|b| b.pane)
    }

    fn session_is_shared(&self, machine: &MachineId, session: &SessionId) -> bool {
        self.machines.get(machine).and_then(|m| m.sessions.iter().find(|s| s.id == *session)).is_some_and(|s| s.shared)
    }

    fn reply_browser_agent(&mut self, machine: MachineId, call_id: u64, reply: BrowserReply) {
        self.effects.push(Effect::Browser(BrowserEffect::Reply { machine, call_id, reply }));
    }
}

/// Only `Preview` panes on `machine` and `Agent` panes belonging to `(machine, session)`
/// are ever accessible to an agent. `Browse` and `RemoteDesktop` are ALWAYS excluded.
fn pane_accessible_to(b: &BrowserPane, machine: &MachineId, session: &SessionId) -> bool {
    match &b.mode {
        BrowserMode::Browse | BrowserMode::RemoteDesktop { .. } => false,
        BrowserMode::Preview { machine: m, .. } => m == machine,
        BrowserMode::Agent { machine: m, session: s } => m == machine && s == session,
    }
}
