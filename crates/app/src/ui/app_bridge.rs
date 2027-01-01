//! Strict allowlisted dispatcher for generic remote/local App Bridge calls.
//! Never exposes raw `app.sock` (`input`, `quit`, `shot`, or arbitrary `do`).

use super::{App, automation_layouts};
use crate::language::Languages;
use crate::model::commands::Command;
use crate::model::layout::WindowId;
use crate::model::layouts::names;
use crate::model::machines::MachineId;
use serde_json::{Value, json};
use std::path::PathBuf;
use tokio::sync::oneshot;
use yori_client::{AppAsk, AppReply, TerminalId};
use yori_proto::app_bridge::{MAX_APP_BRIDGE_ERROR, MAX_APP_BRIDGE_RESULT};

/// A `layout.switch` bridge call waiting for the config thread to finish
/// loading and applying a custom layout file.
pub(super) struct PendingSwitch {
    window: WindowId,
    expected: String,
    reply: oneshot::Sender<AppReply>,
}

impl App {
    /// Handle one allowlisted App Bridge call on the event loop, sending the
    /// reply on `reply` (either synchronously or once config-thread I/O finishes)
    /// and returning whether windows need a redraw.
    pub(super) fn handle_app_bridge(
        &mut self,
        machine: MachineId,
        ask: AppAsk,
        reply: oneshot::Sender<AppReply>,
    ) -> bool {
        if self.workspace.machines.get(&machine).is_none_or(|m| m.is_shared()) {
            let _ = reply.send(err_reply("app-bridge is only available on owned machines"));
            return false;
        }
        if is_read_only_layout(&ask.command) {
            spawn_read_only(self.paths.config.clone(), ask.command, ask.params_json, reply);
            return false;
        }
        if ask.command == "layout.write" {
            self.enqueue_bridge_write(ask.params_json, reply);
            return false;
        }
        let params = match parse_params(&ask.params_json) {
            Ok(v) => v,
            Err(why) => {
                let _ = reply.send(err_reply(&why));
                return false;
            }
        };
        let target = self.window_for_caller(&machine, ask.terminal_id);
        let before = self.workspace.layout.current();
        self.enter_window(target);
        let redraw = match ask.command.as_str() {
            "layout.list" => {
                let _ = reply.send(json_to_reply(automation_layouts::list(&self.paths.config, &self.workspace)));
                false
            }
            "layout.switch" => self.bridge_layout_switch(target, &params, reply),
            other => {
                let _ = reply.send(err_reply(&format!("unknown app-bridge command `{other}`")));
                false
            }
        };
        if before != target {
            self.enter_window(before);
        }
        redraw
    }

    fn enqueue_bridge_write(&mut self, params_json: String, reply: oneshot::Sender<AppReply>) {
        let queued = self.config.run_layout_write(Box::new(move |config| {
            let value = match parse_params(&params_json) {
                Ok(params) => automation_layouts::write_on_disk(config, &params),
                Err(why) => json!({"ok": false, "error": why}),
            };
            let saved = value["ok"] == true;
            let answer = json_to_reply(value);
            (
                saved,
                Box::new(move || {
                    let _ = reply.send(answer);
                }),
            )
        }));
        if let Err(why) = queued {
            // If the config queue was full, `work` was dropped along with `reply`.
            let _ = Languages::english(&why);
        }
    }

    fn bridge_layout_switch(&mut self, target: WindowId, params: &Value, reply: oneshot::Sender<AppReply>) -> bool {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            let _ = reply.send(err_reply("`layout.switch` needs a string `name`"));
            return false;
        };
        if let Err(why) = self.run_command(Command::SwitchLayout, &[name.to_owned()]) {
            let _ = reply.send(err_reply(&Languages::english(&why)));
            return false;
        }
        if let Some(asked) = self.workspace.view_of(target).and_then(|v| v.layout.asked.clone()) {
            self.bridge_switches.push(PendingSwitch { window: target, expected: asked, reply });
            self.follow_layouts();
            return true;
        }
        let _ = reply.send(self.switch_outcome(target, name));
        true
    }

    /// Resolve any pending `layout.switch` calls once the config thread has
    /// loaded and applied (or rejected) their custom layout files.
    pub(super) fn finish_bridge_switches(&mut self) {
        let pending = std::mem::take(&mut self.bridge_switches);
        for item in pending {
            let still_loading = self
                .workspace
                .view_of(item.window)
                .is_some_and(|v| v.layout.asked.as_deref().is_some_and(|a| names::same(a, &item.expected)));
            if still_loading && self.workspace.layouts.found.file(&item.expected).is_none() {
                self.bridge_switches.push(item);
                continue;
            }
            let _ = item.reply.send(self.switch_outcome(item.window, &item.expected));
        }
    }

    fn switch_outcome(&self, window: WindowId, expected: &str) -> AppReply {
        let Some(view) = self.workspace.view_of(window) else {
            return err_reply("target window closed before layout switch completed");
        };
        let showing = view.layout.showing();
        if names::same(showing, expected) {
            return json_to_reply(json!({"ok": true, "showing": showing}));
        }
        if let Some(file) = self.workspace.layouts.found.file(expected)
            && let Err(mistake) = &file.says
        {
            return err_reply(&Languages::english(&mistake.wrong.says.clone().into()));
        }
        err_reply(&format!("layout `{expected}` could not be applied"))
    }

    /// Prefer the window displaying `(machine, terminal_id)`, else front window.
    fn window_for_caller(&self, machine: &MachineId, terminal_id: Option<u64>) -> WindowId {
        if let Some(tid) = terminal_id {
            let target_id = TerminalId::new(yori_proto::id_address(tid));
            if let Some(window) = self.workspace.window_of_terminal(machine, &target_id) {
                return window;
            }
        }
        self.workspace.front_window()
    }
}

fn is_read_only_layout(command: &str) -> bool {
    matches!(command, "layout.guide" | "layout.read" | "layout.check")
}

/// Run read-only layout calls (including 4 MiB draft checks) off the UI thread
/// so parsing or disk reads never stall a frame.
fn spawn_read_only(config: PathBuf, command: String, params_json: String, reply: oneshot::Sender<AppReply>) {
    let _ = std::thread::Builder::new().name("yori-app-bridge-read".into()).spawn(move || {
        let answer = match parse_params(&params_json) {
            Err(why) => err_reply(&why),
            Ok(params) => {
                let value = match command.as_str() {
                    "layout.guide" => automation_layouts::guide(&config, params["schema"] == true),
                    "layout.read" => automation_layouts::read(&config, &params),
                    "layout.check" => automation_layouts::check(&config, &params),
                    other => json!({"ok": false, "error": format!("unknown app-bridge command `{other}`")}),
                };
                json_to_reply(value)
            }
        };
        let _ = reply.send(answer);
    });
}

fn parse_params(raw: &str) -> Result<Value, String> {
    if raw.trim().is_empty() {
        return Ok(json!({}));
    }
    let val: Value = serde_json::from_str(raw).map_err(|e| format!("invalid params JSON: {e}"))?;
    if !val.is_object() {
        return Err("params_json must be a JSON object".into());
    }
    Ok(val)
}

fn clamp_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

fn err_reply(message: &str) -> AppReply {
    AppReply { ok: false, result_json: String::new(), error: clamp_utf8(message, MAX_APP_BRIDGE_ERROR) }
}

fn json_to_reply(mut value: Value) -> AppReply {
    if value["ok"] == true {
        let result_json = value.to_string();
        if result_json.len() > MAX_APP_BRIDGE_RESULT {
            return err_reply("app-bridge response exceeds maximum size");
        }
        return AppReply { ok: true, result_json, error: String::new() };
    }
    let raw_error = value.get("error").and_then(Value::as_str).unwrap_or("Yori app refused the request");
    let error = clamp_utf8(raw_error, MAX_APP_BRIDGE_ERROR);
    if let Some(obj) = value.as_object_mut() {
        obj.remove("ok");
        obj.remove("error");
    }
    let result_json = if value.as_object().is_some_and(|m| !m.is_empty()) {
        let raw = value.to_string();
        if raw.len() <= MAX_APP_BRIDGE_RESULT { raw } else { String::new() }
    } else {
        String::new()
    };
    AppReply { ok: false, result_json, error }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_to_reply_preserves_diagnostics_and_clamps_limits() {
        let reply = json_to_reply(json!({
            "ok": false,
            "error": "bad layout",
            "path": "root.type",
            "line": 3,
            "column": 9
        }));
        assert!(!reply.ok);
        assert_eq!(reply.error, "bad layout");
        let extra: Value = serde_json::from_str(&reply.result_json).unwrap();
        assert_eq!(extra["path"], "root.type");
        assert_eq!(extra["line"], 3);
        assert_eq!(extra["column"], 9);

        let long_err = "é".repeat(MAX_APP_BRIDGE_ERROR);
        let clamped = err_reply(&long_err);
        assert!(clamped.error.len() <= MAX_APP_BRIDGE_ERROR);
        assert!(!clamped.error.is_empty());

        let huge_ok = json_to_reply(json!({"ok": true, "blob": "a".repeat(MAX_APP_BRIDGE_RESULT + 16)}));
        assert!(!huge_ok.ok);
        assert!(huge_ok.error.contains("maximum size"));
    }

    #[test]
    fn read_only_allowlist_excludes_mutations_and_raw_automation() {
        assert!(is_read_only_layout("layout.guide"));
        assert!(is_read_only_layout("layout.read"));
        assert!(is_read_only_layout("layout.check"));
        for forbidden in ["layout.write", "layout.switch", "input", "quit", "shot", "do"] {
            assert!(!is_read_only_layout(forbidden), "{forbidden}");
        }
    }
}
