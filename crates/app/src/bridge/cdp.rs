//! Loopback Chrome DevTools Protocol (CDP) WebSocket tunnel manager on the
//! `yori-app` async runtime (Gate M8g, T8g.3).
//!
//! Connects strictly to the process-isolated Agent/Preview `YoriBrowser` helper
//! on `127.0.0.1:<port>` (NEVER the personal `Browse` helper). Pre-buffers
//! frames arriving between `CdpOpen` and `CdpAttach` so short-lived one-shot
//! CDP clients never lose their first command frame.

use super::Notify;
use super::cdp_http::current_target_ids;
use super::notice::Notice;
use crate::model::browser::agent::NewPageRequest;
use crate::model::machines::MachineId;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use yori_client::Client;
use yori_client::cdp_ws::{WsMsg, client_handshake, read_msg, write_close, write_pong, write_text};

/// Parameters to attach one remote CDP stream to the local isolated Agent helper.
pub(super) struct AttachSpec {
    pub(super) machine: MachineId,
    pub(super) cdp_id: u64,
    pub(super) port: u16,
    pub(super) path: String,
}

struct StreamEntry {
    tx: mpsc::UnboundedSender<String>,
    pending_rx: Option<mpsc::UnboundedReceiver<String>>,
}

type StreamMap = HashMap<(MachineId, u64), StreamEntry>;
type AllowedMap = HashMap<(MachineId, u64), u16>;

/// Shared registry of active CDP WebSocket tunnels from remote agents to the
/// local isolated Agent `YoriBrowser` helper.
#[derive(Clone, Default)]
pub(super) struct CdpTunnels {
    streams: Arc<Mutex<StreamMap>>,
    allowed: Arc<Mutex<AllowedMap>>,
}

impl CdpTunnels {
    /// Update the consented loopback CDP port for `(machine, session)` so already-
    /// consented `CdpOpen` and `cdp_http` calls run on the bridge thread with zero UI wait.
    pub(super) fn set_session_port(&self, machine: &MachineId, session: u64, port: Option<u16>) {
        let mut allowed = self.allowed.lock().unwrap();
        let key = (machine.clone(), session);
        match port {
            Some(p) => {
                allowed.insert(key, p);
            }
            None => {
                allowed.remove(&key);
            }
        }
    }

    /// Look up the consented loopback CDP port for `(machine, session)`, if active.
    pub(super) fn allowed_port(&self, machine: &MachineId, session: u64) -> Option<u16> {
        self.allowed.lock().unwrap().get(&(machine.clone(), session)).copied()
    }

    /// Pre-register `cdp_id` as soon as `CdpOpen` arrives on the bridge thread so
    /// frames sent immediately by the client are buffered while the UI approves attach.
    pub(super) fn prepare(&self, machine: &MachineId, cdp_id: u64) {
        let (tx, rx) = mpsc::unbounded_channel();
        self.streams.lock().unwrap().insert((machine.clone(), cdp_id), StreamEntry { tx, pending_rx: Some(rx) });
    }

    /// Forward an inbound CDP frame from the remote agent to its local helper WS.
    pub(super) fn deliver_frame(&self, machine: &MachineId, cdp_id: u64, payload: String) {
        if let Some(entry) = self.streams.lock().unwrap().get(&(machine.clone(), cdp_id)) {
            let _ = entry.tx.send(payload);
        }
    }

    /// Tear down a local helper WS (and any buffered frames) on disconnect or Stop.
    pub(super) fn close_local(&self, machine: &MachineId, cdp_id: u64) {
        self.streams.lock().unwrap().remove(&(machine.clone(), cdp_id));
    }

    /// Attach `spec.cdp_id` to `ws://127.0.0.1:<port><path>` on the isolated Agent helper.
    /// Idempotent: if the bridge fast path already attached `cdp_id`, this is a no-op.
    pub(super) fn attach(
        &self,
        client: Option<Arc<Client>>,
        spec: AttachSpec,
        notify: Notify,
        tasks: &mut Vec<tokio::task::JoinHandle<()>>,
    ) {
        let Some(client) = client else { return };
        let Some(rx) = self.claim_rx(&spec.machine, spec.cdp_id) else { return };
        let tunnels = self.clone();
        tasks.push(tokio::spawn(async move {
            let (machine, cdp_id) = (spec.machine.clone(), spec.cdp_id);
            let err = run_ws_tunnel(client.clone(), spec, rx, notify).await;
            tunnels.close_local(&machine, cdp_id);
            let reason = err.err().map(|e| e.to_string()).unwrap_or_else(|| "CDP tunnel closed".into());
            let _ = client.close_browser_cdp(cdp_id, reason).await;
        }));
    }

    /// Close `cdp_id` both locally and on the remote daemon.
    pub(super) fn close(
        &self,
        client: Option<Arc<Client>>,
        target: (&MachineId, u64),
        reason: String,
        tasks: &mut Vec<tokio::task::JoinHandle<()>>,
    ) {
        let (machine, cdp_id) = target;
        self.close_local(machine, cdp_id);
        if let Some(client) = client {
            tasks.push(tokio::spawn(async move {
                let _ = client.close_browser_cdp(cdp_id, reason).await;
            }));
        }
    }

    fn claim_rx(&self, machine: &MachineId, cdp_id: u64) -> Option<mpsc::UnboundedReceiver<String>> {
        let mut streams = self.streams.lock().unwrap();
        let key = (machine.clone(), cdp_id);
        if let Some(entry) = streams.get_mut(&key) {
            return entry.pending_rx.take();
        }
        let (tx, rx) = mpsc::unbounded_channel();
        streams.insert(key, StreamEntry { tx, pending_rx: None });
        Some(rx)
    }
}

async fn run_ws_tunnel(
    client: Arc<Client>,
    spec: AttachSpec,
    mut from_agent: mpsc::UnboundedReceiver<String>,
    notify: Notify,
) -> std::io::Result<()> {
    let mut stream = TcpStream::connect(("127.0.0.1", spec.port)).await?;
    let _ = stream.set_nodelay(true);
    client_handshake(&mut stream, &format!("127.0.0.1:{}", spec.port), &spec.path).await?;
    let (mut rd, mut wr) = stream.into_split();

    let (pong_tx, mut pong_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let client_rd = client.clone();
    let cdp_id = spec.cdp_id;
    let reader = tokio::spawn(async move {
        loop {
            match read_msg(&mut rd).await {
                Ok(WsMsg::Text(text)) => {
                    if client_rd.send_browser_cdp_frame(cdp_id, text).await.is_err() {
                        break;
                    }
                }
                Ok(WsMsg::Ping(data)) => {
                    let _ = pong_tx.send(data);
                }
                Ok(WsMsg::Close) | Err(_) => break,
            }
        }
    });

    loop {
        tokio::select! {
            Some(data) = pong_rx.recv() => {
                if write_pong(&mut wr, &data, true).await.is_err() { break; }
            }
            frame = from_agent.recv() => match frame {
                Some(text) => {
                    if let Some((req_id, url)) = intercept_create_target(&text) {
                        let before_ids = current_target_ids(spec.port).await;
                        notify.send(Notice::BrowserCdpNewPage(NewPageRequest {
                            machine: spec.machine.clone(),
                            cdp_id,
                            req_id,
                            url,
                            before_ids,
                        })).await;
                        continue;
                    }
                    if write_text(&mut wr, &text, true).await.is_err() { break; }
                }
                None => {
                    let _ = write_close(&mut wr, true).await;
                    break;
                }
            }
        }
    }
    reader.abort();
    Ok(())
}

fn intercept_create_target(text: &str) -> Option<(u64, String)> {
    if !text.contains("Target.createTarget") {
        return None;
    }
    let v: Value = serde_json::from_str(text).ok()?;
    if v.get("method").and_then(Value::as_str) != Some("Target.createTarget") {
        return None;
    }
    let req_id = v.get("id").and_then(Value::as_u64)?;
    let url = v.pointer("/params/url").and_then(Value::as_str).unwrap_or("about:blank").to_string();
    Some((req_id, url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_delivered_between_open_and_attach_are_buffered_in_order() {
        let tunnels = CdpTunnels::default();
        let machine = MachineId::new("local");
        tunnels.prepare(&machine, 7);
        tunnels.deliver_frame(&machine, 7, r#"{"id":1,"method":"Runtime.evaluate"}"#.into());
        tunnels.deliver_frame(&machine, 7, r#"{"id":2,"method":"Page.getNavigationHistory"}"#.into());

        let mut rx = tunnels.claim_rx(&machine, 7).expect("prepared rx");
        assert_eq!(rx.try_recv().unwrap(), r#"{"id":1,"method":"Runtime.evaluate"}"#);
        assert_eq!(rx.try_recv().unwrap(), r#"{"id":2,"method":"Page.getNavigationHistory"}"#);
        assert!(tunnels.claim_rx(&machine, 7).is_none(), "second attach is idempotent no-op");
    }
}
