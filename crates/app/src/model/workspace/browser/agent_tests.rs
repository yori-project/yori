//! Unit tests for cross-machine isolated CDP Browser Agent consent, profile
//! isolation, stream attach/revocation, and `Target.createTarget` (Gate M8g, T8g.3).

use crate::model::browser::agent::{AgentConsent, NewPageRequest};
use crate::model::browser::state::{AddressEdit, BrowserEffect, BrowserNotice};
use crate::model::browser::{Hit, RuntimeStatus};
use crate::model::machines::MachineId;
use crate::model::workspace::Effect;
use crate::model::workspace::tests::{T, connected_one};
use yori_client::{BrowserAsk, BrowserCdpOpen, BrowserReply, Role, Session, SessionId, Structure};

fn make_ask(call_id: u64, session: u64, action: &str, params_json: &str) -> BrowserAsk {
    BrowserAsk {
        call_id,
        session,
        caller_terminal: "work/1".into(),
        action: action.into(),
        target: String::new(),
        params_json: params_json.into(),
    }
}

fn take_replies(effects: &[Effect]) -> Vec<(u64, BrowserReply)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Browser(BrowserEffect::Reply { call_id, reply, .. }) => Some((*call_id, reply.clone())),
            _ => None,
        })
        .collect()
}

fn setup_workspace(shared: bool) -> (T, MachineId, u64) {
    let (mut w, _) = connected_one();
    let machine = w.machines.local_id().clone();
    let raw_sid = 0x42u64;
    let sid = SessionId::new(yori_proto::id_address(raw_sid));
    w.on_sessions(vec![Session {
        id: sid,
        name: "work".into(),
        terminals: vec![],
        structure: Structure::default(),
        shared,
        role: Role::Owner,
    }]);
    w.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready));
    let _ = w.take_effects();
    (w, machine, raw_sid)
}

#[test]
fn browse_panes_are_never_reused_by_cdp_agents() {
    let (mut w, machine, sid) = setup_workspace(false);
    let human_pane = w.open_browser_tab(Some("https://mail.example.com".into()));
    let _ = w.take_effects();

    // `cdp_open` must NOT attach to the personal Browse pane — it spawns a separate Agent pane.
    w.on_browser_ask(machine, make_ask(1, sid, "cdp_open", "{}"));
    assert_eq!(w.browsers.panes.len(), 2);
    assert!(matches!(w.browsers.panes[&human_pane].agent, AgentConsent::None));
    let agent_pane = *w.browsers.panes.keys().find(|&&p| p != human_pane).unwrap();
    assert!(matches!(w.browsers.panes[&agent_pane].agent, AgentConsent::Pending { .. }));
    assert_eq!(w.saved_browsers().len(), 1, "only personal Browse pane is persisted");
}

#[test]
fn shared_session_is_refused() {
    let (mut w, machine, sid) = setup_workspace(true);
    w.on_browser_ask(machine, make_ask(1, sid, "cdp_open", "{}"));
    let replies = take_replies(&w.take_effects());
    assert_eq!(replies.len(), 1);
    assert!(!replies[0].1.ok);
    assert!(replies[0].1.error.contains("solo"));
}

#[test]
fn deny_closes_newly_spawned_agent_pane_without_starting_cdp() {
    let (mut w, machine, sid) = setup_workspace(false);
    w.on_browser_ask(machine, make_ask(10, sid, "cdp_open", "{}"));
    assert!(take_replies(&w.take_effects()).is_empty());

    let pane = *w.browsers.panes.keys().next().unwrap();
    w.browser_click(Hit::AgentDeny(pane));
    let effects = w.take_effects();
    let replies = take_replies(&effects);
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].0, 10);
    assert!(!replies[0].1.ok);
    assert!(replies[0].1.error.contains("denied"));
    assert!(w.browsers.panes.is_empty());
}

#[test]
fn allow_starts_agent_cdp_attaches_streams_and_stop_tears_them_down() {
    let (mut w, machine, sid) = setup_workspace(false);

    w.on_browser_ask(machine.clone(), make_ask(1, sid, "cdp_open", "{}"));
    let _ = w.take_effects();
    let pane = *w.browsers.panes.keys().next().unwrap();

    // Allow requests the isolated Agent helper runtime.
    w.browser_click(Hit::AgentAllow(pane));
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::EnsureAgentRuntime))));

    // Agent helper reports its loopback CDP port -> flushes pending cdp_open HTTP readiness check.
    w.on_browser_notice(BrowserNotice::AgentCdpPort(Some(49152)));
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::CdpHttp { call_id: 1, port: 49152, open_url: Some(_), .. })
    )));

    // `/json/list` HTTP discovery flows to loopback port 49152.
    w.on_browser_ask(machine.clone(), make_ask(2, sid, "cdp_http", r#"{"path":"/json/list"}"#));
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::CdpHttp { call_id: 2, port: 49152, path, open_url: None, .. })
            if path == "/json/list"
    )));

    // WebSocket tunnel attaches cleanly.
    w.on_browser_cdp_open(
        machine.clone(),
        BrowserCdpOpen {
            cdp_id: 7,
            session: sid,
            caller_terminal: "work/1".into(),
            path: "/devtools/browser/a".into(),
        },
    );
    let effects = w.take_effects();
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::CdpAttach { cdp_id: 7, port: 49152, .. })))
    );

    // Intercepted Target.createTarget adds a new tab inside the existing Agent pane and polls for its target id.
    w.on_browser_cdp_new_page(NewPageRequest {
        machine: machine.clone(),
        cdp_id: 7,
        req_id: 99,
        url: "https://example.com".into(),
        before_ids: vec!["t1".into()],
    });
    let effects = w.take_effects();
    assert_eq!(w.browsers.panes.len(), 1);
    assert_eq!(w.browsers.panes[&pane].tabs.len(), 2);
    assert_eq!(w.browsers.panes[&pane].active_tab().url, "https://example.com");
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::CdpTargetCreated { cdp_id: 7, req_id: 99, port: 49152, .. })
    )));

    // Clicking Stop revokes consent and immediately tears down live CDP stream 7.
    w.browser_click(Hit::AgentStop(pane));
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::CdpClose { cdp_id: 7, .. }))));
}

#[test]
fn agent_pane_allows_user_url_bar_editing_and_tabs_while_driving() {
    let (mut w, machine, sid) = setup_workspace(false);
    w.on_browser_ask(machine, make_ask(1, sid, "cdp_open", "{}"));
    let pane = *w.browsers.panes.keys().next().unwrap();
    w.browser_click(Hit::AgentAllow(pane));
    w.on_browser_notice(BrowserNotice::AgentCdpPort(Some(49152)));
    let _ = w.take_effects();

    assert!(w.browsers.panes[&pane].address_editable());
    assert!(w.browsers.panes[&pane].supports_tabs());
    w.browser_click(Hit::Address(pane));
    assert!(w.browsers.panes[&pane].active_tab().editing_address);
    w.browser_address_edit(pane, AddressEdit::Insert("http://localhost:3000/dashboard".into()));
    w.browser_address_edit(pane, AddressEdit::Submit);
    assert_eq!(w.browsers.panes[&pane].active_tab().url, "http://localhost:3000/dashboard");
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::Send(crate::model::browser::protocol::HostMsg::Navigate { url, .. }))
            if url == "http://localhost:3000/dashboard"
    )));

    w.browser_click(Hit::TabNew(pane));
    assert_eq!(w.browsers.panes[&pane].tabs.len(), 2);
    assert!(w.browsers.panes[&pane].active_tab().editing_address);
}

#[test]
fn denied_agent_ask_never_starts_or_downloads_browser_runtime() {
    let (mut w, machine, sid) = setup_workspace(false);
    let _ = w.take_effects();

    w.on_browser_ask(machine, make_ask(1, sid, "cdp_open", r#"{"url":"https://example.com"}"#));
    let pane = *w.browsers.panes.keys().next().unwrap();
    let effects_before_decision = w.take_effects();
    assert!(
        !effects_before_decision.iter().any(|e| matches!(
            e,
            Effect::Browser(
                BrowserEffect::EnsureRuntime | BrowserEffect::EnsureAgentRuntime | BrowserEffect::InstallRuntime
            )
        )),
        "pending agent ask must not start or download runtime before Allow: {effects_before_decision:?}"
    );

    w.browser_click(Hit::AgentDeny(pane));
    let effects_after_deny = w.take_effects();
    assert!(w.browsers.panes.is_empty());
    assert!(
        !effects_after_deny.iter().any(|e| matches!(
            e,
            Effect::Browser(
                BrowserEffect::EnsureRuntime | BrowserEffect::EnsureAgentRuntime | BrowserEffect::InstallRuntime
            )
        )),
        "denied agent ask must not download runtime: {effects_after_deny:?}"
    );
}

#[test]
fn expired_public_blocked_refuses_public_urls_but_allows_localhost() {
    use crate::model::browser::manifest::ExpiryState;
    let (mut w, _, _) = setup_workspace(false);
    let pane = w.open_browser_tab(None);
    w.on_browser_notice(BrowserNotice::Expiry(ExpiryState::PublicBlocked));
    let _ = w.take_effects();

    w.browser_navigate(pane, "https://example.com");
    assert_eq!(w.browsers.panes[&pane].active_tab().url, "about:blank");

    w.browser_navigate(pane, "http://localhost:3000/preview");
    assert_eq!(w.browsers.panes[&pane].active_tab().url, "http://localhost:3000/preview");
}
