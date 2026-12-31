//! Generic Owner App Bridge host registration and incoming call routing over
//! Yori's existing authenticated daemon connection (local, remote QUIC/relay,
//! macOS, Linux, and Windows).

use super::Notify;
use super::cdp::CdpTunnels;
use super::cdp_http::{self, HttpSpec};
use super::notice::Notice;
use crate::model::browser::agent::sanitize_cdp_path;
use crate::model::machines::MachineId;
use std::sync::Arc;
use tokio::sync::oneshot;
use yori_client::{AppAsk, AppReply, BrowserAsk, BrowserReply, Client};

/// Send one browser control reply over generic `app-bridge` when supported,
/// falling back to legacy `BrowserRespond` for pre-`0.2.8` daemons.
pub(super) async fn send_browser_reply(client: &Client, call_id: u64, reply: BrowserReply) {
    if client.supports_app_bridge() {
        let app_reply = AppReply { ok: reply.ok, result_json: reply.result_json, error: reply.error };
        let _ = client.respond_app_ask(call_id, app_reply).await;
    } else {
        let _ = client.respond_browser_ask(call_id, reply).await;
    }
}

/// Register this `yori-app` as an Owner App Bridge host on `client`.
///
/// Fast-paths `browser.cdp_http` when the session is already consented,
/// forwards `browser.*` consent asks to [`Notice::BrowserAsk`], and routes
/// all other allowlisted commands to the UI event loop via [`Notice::AppBridgeAsk`].
pub(super) async fn host(client: Arc<Client>, machine: MachineId, tunnels: CdpTunnels, notify: Notify) {
    let Ok(mut asks) = client.register_app_bridge().await else { return };
    let mut tasks = Vec::new();
    while let Some(ask) = asks.recv().await {
        tasks.retain(|t: &tokio::task::JoinHandle<()>| !t.is_finished());
        if let Some(action) = ask.command.strip_prefix("browser.").map(str::to_owned) {
            route_browser(&client, &machine, &tunnels, &notify, &mut tasks, ask, &action).await;
            continue;
        }
        let call_id = ask.call_id;
        let (tx, rx) = oneshot::channel();
        notify.send(Notice::AppBridgeAsk(machine.clone(), ask, tx)).await;
        let client_reply = client.clone();
        tasks.push(tokio::spawn(async move {
            let reply = rx.await.unwrap_or_else(|_| AppReply {
                ok: false,
                result_json: String::new(),
                error: "Yori app closed before answering".into(),
            });
            let _ = client_reply.respond_app_ask(call_id, reply).await;
        }));
    }
}

async fn route_browser(
    client: &Arc<Client>,
    machine: &MachineId,
    tunnels: &CdpTunnels,
    notify: &Notify,
    tasks: &mut Vec<tokio::task::JoinHandle<()>>,
    ask: AppAsk,
    action: &str,
) {
    if action == "cdp_http"
        && let Some(port) = tunnels.allowed_port(machine, ask.session)
    {
        let path = sanitize_cdp_path(&ask.params_json);
        let spec = HttpSpec { call_id: ask.call_id, port, path, open_url: None };
        cdp_http::http_get(Some(client.clone()), spec, tasks);
        return;
    }
    let browser_ask = BrowserAsk {
        call_id: ask.call_id,
        session: ask.session,
        caller_terminal: ask.caller_terminal,
        action: action.to_string(),
        target: String::new(),
        params_json: ask.params_json,
    };
    notify.send(Notice::BrowserAsk { machine: machine.clone(), ask: browser_ask }).await;
}
