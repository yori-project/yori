//! Ephemeral per-pane consent tracking for cross-machine isolated Chrome
//! DevTools Protocol (CDP) agent control (Gate M8g, T8g.3).

use crate::model::machines::MachineId;
use yori_client::{BrowserAsk, BrowserReply, SessionId};

/// One queued control call (`cdp_open` / `cdp_http`) waiting for human consent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAsk {
    /// Machine whose daemon forwarded the call.
    pub machine: MachineId,
    /// Validated ask payload.
    pub ask: BrowserAsk,
}

/// Ephemeral consent state for one Preview or Agent browser pane.
///
/// Never persisted to `window-state.json` and never granted on `BrowserMode::Browse`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AgentConsent {
    /// No agent has asked to drive this pane.
    #[default]
    None,
    /// Waiting for the human to click Allow or Deny.
    Pending {
        /// Machine the calling agent is running on.
        machine: MachineId,
        /// Solo session on `machine`.
        session: SessionId,
        /// Caller terminal label (e.g. `work/1`).
        caller_terminal: String,
        /// True when this pane was newly created for this ask (closed on Deny).
        created_for_ask: bool,
        /// Pending asks queued behind this consent prompt.
        queue: Vec<PendingAsk>,
    },
    /// Human clicked Allow; agents in `(machine, session)` may drive the isolated
    /// Agent/Preview browser helper via CDP until the pane closes or the human clicks Stop.
    Allowed {
        /// Machine the approved session belongs to.
        machine: MachineId,
        /// Solo session on `machine`.
        session: SessionId,
    },
}

impl AgentConsent {
    /// True when an agent is actively allowed to drive this pane.
    pub fn is_driving(&self) -> bool {
        matches!(self, AgentConsent::Allowed { .. })
    }

    /// True when `(machine, session)` already holds live consent on this pane.
    pub fn allows(&self, machine: &MachineId, session: &SessionId) -> bool {
        matches!(self, AgentConsent::Allowed { machine: m, session: s } if m == machine && s == session)
    }
}

/// Intercepted `Target.createTarget` request from `chrome-devtools-mcp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPageRequest {
    /// Machine whose daemon owns `cdp_id`.
    pub machine: MachineId,
    /// Live tunnel id.
    pub cdp_id: u64,
    /// JSON-RPC request id to answer once CEF registers the new target.
    pub req_id: u64,
    /// Requested initial URL.
    pub url: String,
    /// Target IDs already known before creating the pane.
    pub before_ids: Vec<String>,
}

/// Build a failure [`BrowserReply`].
pub fn err_reply(message: impl Into<String>) -> BrowserReply {
    BrowserReply { ok: false, result_json: String::new(), error: message.into() }
}

/// Build a success [`BrowserReply`] from a JSON value.
pub fn ok_reply(value: &serde_json::Value) -> BrowserReply {
    BrowserReply { ok: true, result_json: value.to_string(), error: String::new() }
}

/// Whether `path` is a safe DevTools discovery HTTP request target (`/json...`
/// without whitespace or ASCII control characters).
pub(crate) fn is_safe_cdp_path(path: &str) -> bool {
    path.starts_with("/json") && path.bytes().all(|b| b > 0x20 && b != 0x7f)
}

/// Extract a sanitized DevTools discovery path from JSON params, defaulting to
/// `"/json/version"` whenever missing or unsafe.
pub(crate) fn sanitize_cdp_path(params_json: &str) -> String {
    serde_json::from_str::<serde_json::Value>(params_json)
        .ok()
        .and_then(|v| v.get("path").and_then(serde_json::Value::as_str).map(str::to_string))
        .filter(|p| is_safe_cdp_path(p))
        .unwrap_or_else(|| "/json/version".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_cdp_path_rejects_control_chars_whitespace_and_non_json_paths() {
        assert_eq!(sanitize_cdp_path(r#"{"path":"/json/list"}"#), "/json/list");
        assert_eq!(sanitize_cdp_path(r#"{"path":"/json/version"}"#), "/json/version");
        for bad in [
            r#"{"path":"/json/list HTTP/1.1\r\nX-Injected: 1"}"#,
            r#"{"path":"/json/list\r\n"}"#,
            r#"{"path":"/json/list\n"}"#,
            r#"{"path":"/json/list\tfoo"}"#,
            r#"{"path":"/json/list\u007f"}"#,
            r#"{"path":"/etc/passwd"}"#,
            r#"{"path":"http://evil/json"}"#,
            r#"{}"#,
        ] {
            assert_eq!(sanitize_cdp_path(bad), "/json/version", "expected fallback for {bad}");
        }
    }
}
