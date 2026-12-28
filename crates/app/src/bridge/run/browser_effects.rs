//! Carrying out embedded browser effects in [`Carrier`]: what an agent's call
//! is answered, and the tunnels to a page's debugging port.

use super::Carrier;
use crate::bridge::{browser, cdp, cdp_http};
use crate::model::browser::state::BrowserEffect;

impl Carrier {
    /// Browser agent control replies and isolated loopback CDP bridge effects.
    pub(super) fn browser_cdp_effect(&mut self, effect: BrowserEffect) {
        match effect {
            BrowserEffect::Reply { machine, call_id, reply } => {
                browser::respond(self.clients.of(&machine), call_id, reply, &mut self.tasks);
            }
            BrowserEffect::CdpHttp { machine, call_id, port, path, open_url } => {
                let spec = cdp_http::HttpSpec { call_id, port, path, open_url };
                cdp_http::http_get(self.clients.of(&machine), spec, &mut self.tasks);
            }
            BrowserEffect::CdpAttach { machine, cdp_id, port, path } => {
                let client = self.clients.of(&machine);
                let spec = cdp::AttachSpec { machine, cdp_id, port, path };
                self.cdp.attach(client, spec, self.notify.clone(), &mut self.tasks);
            }
            BrowserEffect::CdpClose { machine, cdp_id, reason } => {
                self.cdp.close(self.clients.of(&machine), (&machine, cdp_id), reason, &mut self.tasks);
            }
            BrowserEffect::CdpTargetCreated { machine, cdp_id, req_id, port, before_ids } => {
                let spec = cdp_http::TargetCreatedSpec { cdp_id, req_id, port, before_ids };
                cdp_http::finish_target_created(self.clients.of(&machine), spec, &mut self.tasks);
            }
            BrowserEffect::CdpSessionPort { machine, session, port } => {
                if let Some(sid) = yori_proto::parse_id(session.as_str()) {
                    self.cdp.set_session_port(&machine, sid, port);
                }
            }
            BrowserEffect::ProbeTailRemote { pane, machine, start, probe_gen } => {
                let probe = browser::TailRemoteProbe { pane, start, probe_gen };
                browser::probe_tailremote(self.clients.of(&machine), probe, self.notify.clone(), &mut self.tasks);
            }
            _ => {}
        }
    }
}
