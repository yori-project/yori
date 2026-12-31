//! Pane creation, placement, Preview port routing, and `cdp_open` parameter
//! parsing for cross-machine Browser Agent sessions (Gate M8g, T8g.3).

use super::{LaunchRuntime, NewBrowser};
use crate::model::browser::state::BrowserEffect;
use crate::model::browser::{BrowserMode, BrowserPlace, normalise_address};
use crate::model::forwards::{Asker, ForwardsEffect};
use crate::model::layout::{Axis, PaneId};
use crate::model::machines::{MachineId, Place};
use crate::model::workspace::{Effect, Workspace};
use serde_json::Value;
use yori_client::SessionId;

impl Workspace {
    pub(super) fn create_agent_pane(
        &mut self,
        machine: &MachineId,
        session: &SessionId,
        caller: &str,
        url: String,
    ) -> PaneId {
        let pane = self.layout.new_pane_id();
        let place = self.agent_browser_place(machine, session, caller);
        self.insert_browser(NewBrowser {
            pane,
            place,
            mode: BrowserMode::Agent { machine: machine.clone(), session: session.clone() },
            url,
            editing_address: false,
            launch: LaunchRuntime::OnAllow,
        });
        self.finish_browser_change(pane);
        pane
    }

    pub(super) fn ensure_agent_preview_pane(
        &mut self,
        machine: &MachineId,
        session: &SessionId,
        caller: &str,
        remote_port: u16,
    ) -> (PaneId, bool) {
        if let Some(existing) = self.find_preview(machine, remote_port) {
            return (existing, false);
        }
        let local_port = self.resolve_local_port(machine, remote_port);
        let pane = self.layout.new_pane_id();
        let place = self.agent_browser_place(machine, session, caller);
        self.insert_browser(NewBrowser {
            pane,
            place,
            mode: BrowserMode::Preview { machine: machine.clone(), remote_port, local_port, path: "/".into() },
            url: format!("http://localhost:{remote_port}/"),
            editing_address: false,
            launch: LaunchRuntime::OnAllow,
        });
        if let Some(local) = local_port {
            self.effects.push(Effect::Browser(BrowserEffect::SetPreviewRoute { remote_port, local_port: local }));
        } else {
            self.browsers.pending_previews.entry((machine.clone(), remote_port)).or_default().push(pane);
            self.effects.push(Effect::Forwards(ForwardsEffect::Open {
                machine: machine.clone(),
                port: remote_port,
                asker: Asker::Preview(pane, remote_port),
            }));
        }
        self.finish_browser_change(pane);
        (pane, true)
    }

    pub(super) fn apply_approved_open_url(&mut self, pane: PaneId, params_json: &str) {
        if let Some(url) = requested_open_url(params_json)
            && !url.is_empty()
            && self.browsers.panes.get(&pane).is_some_and(|b| matches!(b.mode, BrowserMode::Agent { .. }))
        {
            self.browser_navigate(pane, &url);
        }
    }

    fn agent_browser_place(&mut self, machine: &MachineId, session: &SessionId, caller: &str) -> BrowserPlace {
        if let Some(anchor) = self.find_caller_terminal_pane(machine, session, caller) {
            return BrowserPlace::Beside { anchor, axis: Axis::Right, ratio: 0.5 };
        }
        let tab = self.layout.new_tab_id();
        BrowserPlace::Tab { place: Some(Place::new(machine.clone(), session.clone())), tab }
    }

    fn find_caller_terminal_pane(&self, machine: &MachineId, session: &SessionId, caller: &str) -> Option<PaneId> {
        let term_name = caller.rsplit_once('/').map(|(_, t)| t);
        let exact = term_name.and_then(|name| {
            self.panes
                .shown()
                .find(|(id, p)| {
                    p.machine == *machine
                        && p.session.as_ref() == Some(session)
                        && p.name.as_deref() == Some(name)
                        && self.layout.tab_of(*id).is_some()
                })
                .map(|(id, _)| id)
        });
        exact.or_else(|| {
            self.panes
                .shown()
                .find(|(id, p)| {
                    p.machine == *machine && p.session.as_ref() == Some(session) && self.layout.tab_of(*id).is_some()
                })
                .map(|(id, _)| id)
        })
    }
}

/// Validate `cdp_open` `params_json` (blocks non-`http(s)://` URL schemes).
pub(super) fn validate_open_params(params_json: &str) -> Result<(), String> {
    let Ok(v) = serde_json::from_str::<Value>(params_json) else { return Ok(()) };
    if let Some(raw) = v.get("url").and_then(Value::as_str).filter(|s| !s.is_empty())
        && normalise_address(raw).is_none()
    {
        return Err("only http:// and https:// URLs are allowed in Yori browser panes".into());
    }
    Ok(())
}

/// Extract requested Preview port from `cdp_open` `params_json`, if any.
pub(super) fn requested_open_port(params_json: &str) -> Option<u16> {
    let v: Value = serde_json::from_str(params_json).ok()?;
    v.get("port").and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok())
}

/// Extract normalised URL (or `http://localhost:<port>/`) from `cdp_open` `params_json`.
pub(super) fn requested_open_url(params_json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(params_json).ok()?;
    if let Some(port) = v.get("port").and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()) {
        return Some(format!("http://localhost:{port}/"));
    }
    let raw = v.get("url").and_then(Value::as_str)?;
    normalise_address(raw)
}
