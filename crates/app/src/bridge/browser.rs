//! Cross-machine Browser Agent host registration and CDP event routing
//! over Yori's existing authenticated QUIC / relay connection (Gate M8g, T8g.3).

use super::Notify;
use super::cdp::{AttachSpec, CdpTunnels};
use super::cdp_http::{self, HttpSpec};
use super::notice::Notice;
use crate::model::browser::tailremote::{self, RemoteDesktopStatus};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use serde_json::Value;
use std::sync::Arc;
use yori_client::{BrowserHostEvent, BrowserReply, Client};

/// Register this `yori-app` as an Owner browser host on `client` and route
/// control asks to the model and live CDP frames directly to `tunnels`.
///
/// On machines where this user is not an Owner (shared sessions), the daemon
/// refuses registration and this task exits quietly.
pub(super) async fn host(client: Arc<Client>, machine: MachineId, tunnels: CdpTunnels, notify: Notify) {
    let Ok(mut events) = client.register_browser_host().await else { return };
    let mut fast_tasks = Vec::new();
    while let Some(ev) = events.recv().await {
        fast_tasks.retain(|t: &tokio::task::JoinHandle<()>| !t.is_finished());
        match ev {
            BrowserHostEvent::Ask(ask) if ask.action == "cdp_http" => {
                if let Some(port) = tunnels.allowed_port(&machine, ask.session) {
                    let path = parse_json_path(&ask.params_json);
                    let spec = HttpSpec { call_id: ask.call_id, port, path, open_url: None };
                    cdp_http::http_get(Some(client.clone()), spec, &mut fast_tasks);
                } else {
                    notify.send(Notice::BrowserAsk { machine: machine.clone(), ask }).await;
                }
            }
            BrowserHostEvent::Ask(ask) => {
                notify.send(Notice::BrowserAsk { machine: machine.clone(), ask }).await;
            }
            BrowserHostEvent::CdpOpen(open) => {
                tunnels.prepare(&machine, open.cdp_id);
                if let Some(port) = tunnels.allowed_port(&machine, open.session) {
                    let spec =
                        AttachSpec { machine: machine.clone(), cdp_id: open.cdp_id, port, path: open.path.clone() };
                    tunnels.attach(Some(client.clone()), spec, notify.clone(), &mut fast_tasks);
                }
                notify.send(Notice::BrowserCdpOpen { machine: machine.clone(), open }).await;
            }
            BrowserHostEvent::CdpFrame { cdp_id, payload } => {
                tunnels.deliver_frame(&machine, cdp_id, payload);
            }
            BrowserHostEvent::CdpClose { cdp_id, .. } => {
                tunnels.close_local(&machine, cdp_id);
                notify.send(Notice::BrowserCdpClosed { machine: machine.clone(), cdp_id }).await;
            }
        }
    }
}

fn parse_json_path(params_json: &str) -> String {
    serde_json::from_str::<Value>(params_json)
        .ok()
        .and_then(|v| v.get("path").and_then(Value::as_str).map(str::to_string))
        .filter(|p| p.starts_with("/json"))
        .unwrap_or_else(|| "/json/version".into())
}

/// Send one control reply back to the calling daemon.
pub(super) fn respond(
    client: Option<Arc<Client>>,
    call_id: u64,
    reply: BrowserReply,
    tasks: &mut Vec<tokio::task::JoinHandle<()>>,
) {
    let Some(client) = client else { return };
    tasks.push(tokio::spawn(async move {
        let _ = client.respond_browser_ask(call_id, reply).await;
    }));
}

/// Parameters for one asynchronous TailRemote probe or start task.
pub(super) struct TailRemoteProbe {
    pub(super) pane: PaneId,
    pub(super) start: bool,
    pub(super) probe_gen: u64,
}

/// Probe `tailremote status` (or start `tailremote` when `probe.start` is true) on `client`.
pub(super) fn probe_tailremote(
    client: Option<Arc<Client>>,
    probe: TailRemoteProbe,
    notify: Notify,
    tasks: &mut Vec<tokio::task::JoinHandle<()>>,
) {
    tasks.push(tokio::spawn(async move {
        let status = match client {
            None => RemoteDesktopStatus::Failed("Machine is not connected.".into()),
            Some(c) => {
                let exec = if probe.start { tailremote::start_exec() } else { tailremote::probe_exec() };
                let outer = if probe.start { tailremote::START_TIMEOUT } else { tailremote::PROBE_TIMEOUT }
                    + tailremote::TIMEOUT_CUSHION;
                match tokio::time::timeout(outer, c.exec(exec)).await {
                    Ok(Ok(out)) => tailremote::parse_probe(&out),
                    Ok(Err(err)) => RemoteDesktopStatus::Failed(format!("Could not run tailremote: {err}")),
                    Err(_) => RemoteDesktopStatus::Failed("Timed out waiting for TailRemote.".into()),
                }
            }
        };
        notify.send(Notice::TailRemoteProbed { pane: probe.pane, probe_gen: probe.probe_gen, status }).await;
    }));
}
