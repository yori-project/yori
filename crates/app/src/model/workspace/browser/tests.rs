//! Workspace integration tests for embedded Browser panes (Gate M8g).

use crate::model::browser::protocol::{HelperMsg, HostMsg};
use crate::model::browser::state::{AddressEdit, BrowserEffect, BrowserNotice};
use crate::model::browser::tailremote::{RemoteDesktopStatus, TAILREMOTE_REPO_URL};
use crate::model::browser::{BrowserMode, BrowserPlace, Hit, RuntimeStatus};
use crate::model::forwards::tests::forward;
use crate::model::forwards::{Asker, ForwardsEffect, ForwardsNotice};
use crate::model::layout::Axis;
use crate::model::workspace::tests::{connected_one, far_shell};
use crate::model::workspace::{Effect, SystemOpen};
use yori_client::forwards::Forwarded;

#[test]
fn browser_tab_opens_navigates_and_strips_query_on_save() {
    let (mut w, _) = connected_one();
    let _ = w.take_effects();

    let pane = w.open_browser_tab(None);
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::EnsureRuntime))));

    w.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready));
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::Send(HostMsg::Create { .. })))));

    w.browser_address_edit(pane, AddressEdit::Insert("example.com/docs?token=secret#top".into()));
    w.browser_address_edit(pane, AddressEdit::Submit);
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::Send(HostMsg::Navigate { url, .. }))
            if url == "https://example.com/docs?token=secret#top"
    )));

    let id = w.browsers.panes[&pane].id.0;
    w.on_browser_notice(BrowserNotice::Helper(HelperMsg::State {
        id,
        url: "https://example.com/docs?token=secret#top".into(),
        title: "Docs".into(),
        loading: false,
        back: true,
        forward: false,
    }));
    let tab = w.layout.tab_of(pane).unwrap().id;
    assert_eq!(w.languages.show(&w.tab_title(tab)).text(), "Docs");

    let saved = w.saved();
    assert!(saved.required.is_empty());
    assert_eq!(saved.browsers.len(), 1);
    assert_eq!(saved.browsers[0].url, "https://example.com/docs");
}

#[test]
fn split_browser_overlays_beside_terminal_and_resizes_locally() {
    let (mut w, term_pane) = connected_one();
    let _ = w.take_effects();
    let browser_pane = w.split_browser_beside(term_pane, Axis::Right, Some("https://yori.sh".into())).unwrap();

    let (tab_id, panes) = {
        let tab = w.layout.tab_of(term_pane).unwrap();
        (tab.id, tab.root.panes())
    };
    assert_eq!(panes, vec![term_pane, browser_pane]);
    // Daemon structure must never include browser panes.
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Arrange { .. })));

    // Dragging the Browser split updates ratio locally without touching daemon structure.
    w.set_ratio_of(tab_id, &[], 0.35);
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Arrange { .. })));
    match w.browsers.panes[&browser_pane].place {
        BrowserPlace::Beside { ratio, .. } => assert!((ratio - 0.35).abs() < 1e-4),
        _ => panic!("expected Beside placement"),
    }

    // Closing the browser removes it cleanly and leaves the terminal intact.
    assert!(w.close_browser(browser_pane));
    assert!(w.browsers.panes.is_empty());
    assert_eq!(w.layout.tab_of(term_pane).unwrap().root.panes(), vec![term_pane]);
}

#[test]
fn preview_port_routes_remote_ports_through_forward_and_proxy() {
    let (mut w, build, term_pane) = far_shell(3);
    let _ = w.take_effects();

    let preview = w.preview_port(term_pane, 5173).unwrap();
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Forwards(ForwardsEffect::Open { machine, port: 5173, asker: Asker::Preview(p, 5173) })
            if machine == &build && *p == preview
    )));

    // Forward completes with remapped local port 15173.
    let fwd = Forwarded { forward: forward(5173, 15173), elsewhere: None };
    w.on_forwards(ForwardsNotice::Opened {
        machine: build.clone(),
        port: 5173,
        asker: Asker::Preview(preview, 5173),
        result: Ok(fwd),
    });
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::SetPreviewRoute { remote_port: 5173, local_port: 15173 })
    )));
    assert!(matches!(
        w.browsers.panes[&preview].mode,
        BrowserMode::Preview { remote_port: 5173, local_port: Some(15173), .. }
    ));

    // Clicking preview again reuses the existing preview pane.
    assert_eq!(w.preview_port(term_pane, 5173).unwrap(), preview);
    // Clicking Install triggers InstallRuntime.
    w.browser_click(Hit::Install(preview));
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::InstallRuntime))));
}

#[test]
fn address_bar_select_all_replaces_and_clears() {
    let (mut w, _) = connected_one();
    let pane = w.open_browser_tab(Some("https://example.com/start".into()));
    w.browser_address_edit(pane, AddressEdit::Focus);
    assert!(w.browsers.panes[&pane].active_tab().address_selected);
    w.browser_address_edit(pane, AddressEdit::Insert("https://new.test".into()));
    assert_eq!(w.browsers.panes[&pane].active_tab().address, "https://new.test");
    assert!(!w.browsers.panes[&pane].active_tab().address_selected);

    w.browser_address_edit(pane, AddressEdit::SelectAll);
    assert!(w.browsers.panes[&pane].active_tab().address_selected);
    w.browser_address_edit(pane, AddressEdit::Backspace);
    assert_eq!(w.browsers.panes[&pane].active_tab().address, "");
    assert!(!w.browsers.panes[&pane].active_tab().address_selected);
}

#[test]
fn remote_desktop_tab_probes_starts_and_ignores_stale_generations() {
    let (mut w, build, _) = far_shell(3);
    let _ = w.take_effects();

    let pane = w.open_remote_desktop_tab(build.clone());
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::ProbeTailRemote { pane: p, machine, start: false, probe_gen: 1 })
            if *p == pane && machine == &build
    )));
    // Re-opening focuses the existing Remote Desktop tab for the same machine.
    assert_eq!(w.open_remote_desktop_tab(build.clone()), pane);

    // Runtime becoming Ready before the probe finishes does not create a blank page.
    w.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready));
    assert!(
        !w.take_effects().iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::Send(HostMsg::Create { .. }))))
    );

    // NotInstalled → clicking GitHub opens the upstream TailRemote repo.
    w.on_browser_notice(BrowserNotice::RemoteDesktop { pane, probe_gen: 1, status: RemoteDesktopStatus::NotInstalled });
    w.browser_click(Hit::RemoteDesktopDocs(pane));
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::SystemOpen(SystemOpen::Page(url)) if url == TAILREMOTE_REPO_URL
    )));

    // Stopped → clicking Start probes with `start: true` and bumps probe generation to 2.
    w.on_browser_notice(BrowserNotice::RemoteDesktop { pane, probe_gen: 1, status: RemoteDesktopStatus::Stopped });
    w.browser_click(Hit::RemoteDesktopStart(pane));
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::ProbeTailRemote { pane: p, machine, start: true, probe_gen: 2 })
            if *p == pane && machine == &build
    )));

    // Stale generation 1 result is ignored after generation advanced to 2.
    w.on_browser_notice(BrowserNotice::RemoteDesktop { pane, probe_gen: 1, status: RemoteDesktopStatus::NotInstalled });
    assert!(matches!(
        w.browsers.panes[&pane].mode,
        BrowserMode::RemoteDesktop { status: RemoteDesktopStatus::Starting, .. }
    ));
}

#[test]
fn remote_desktop_install_requires_confirmation_then_opens_terminal() {
    let (mut w, build, _) = far_shell(3);
    let pane = w.open_remote_desktop_tab(build.clone());
    w.on_browser_notice(BrowserNotice::RemoteDesktop { pane, probe_gen: 1, status: RemoteDesktopStatus::NotInstalled });
    let _ = w.take_effects();

    // Clicking Install prompts first and never launches a terminal unconfirmed.
    w.browser_click(Hit::RemoteDesktopInstall(pane));
    assert!(w.win().prompt.is_some());
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
    w.answer(false);
    assert!(w.win().prompt.is_none());
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));

    // Confirming opens a visible terminal on the target machine with the verified installer.
    w.browser_click(Hit::RemoteDesktopInstall(pane));
    w.answer(true);
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::Start { machine, what, .. }
            if machine == &build
                && what.command.as_ref().is_some_and(|cmd| cmd.get(2).is_some_and(|s| s.contains("sha256sum -c")))
    )));
}

#[test]
fn remote_desktop_ready_reconnect_and_cleanup_reconcile_allowlist() {
    let (mut w, build, _) = far_shell(3);
    let pane = w.open_remote_desktop_tab(build.clone());
    w.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready));
    let _ = w.take_effects();

    // Ready → allowlists the viewer host:port and spawns an origin-locked personal-profile page.
    let viewer = "https://dev.tail9a2f.ts.net:7443".to_string();
    w.on_browser_notice(BrowserNotice::RemoteDesktop {
        pane,
        probe_gen: 1,
        status: RemoteDesktopStatus::Ready { url: viewer.clone() },
    });
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::AllowHost { host, port: 7443 }) if host == "dev.tail9a2f.ts.net"
    )));
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::Send(HostMsg::Create { url, profile, locked_origin, .. }))
            if url == &viewer
                && profile == "browse"
                && locked_origin.as_deref() == Some("https://dev.tail9a2f.ts.net:7443")
    )));
    assert!(w.saved().browsers.is_empty());

    // Reconnect while Ready re-probes TailRemote with generation 2.
    w.browser_click(Hit::Reload(pane));
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::ProbeTailRemote { pane: p, machine, start: false, probe_gen: 2 })
            if *p == pane && machine == &build
    )));

    // Transitioning Ready -> Stopped closes the live CEF tab and revokes the proxy allowlist.
    w.on_browser_notice(BrowserNotice::RemoteDesktop { pane, probe_gen: 2, status: RemoteDesktopStatus::Stopped });
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::Send(HostMsg::Close { .. })))));
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::ClearAllowedHost { host, port: 7443 }) if host == "dev.tail9a2f.ts.net"
    )));
}

#[test]
fn split_remote_desktop_beside_terminal_probes_its_machine() {
    let (mut w, build, term_pane) = far_shell(3);
    let _ = w.take_effects();

    let desktop = w.split_remote_desktop_beside(term_pane, Axis::Right).unwrap();
    let panes = w.layout.tab_of(term_pane).unwrap().root.panes();
    assert_eq!(panes, vec![term_pane, desktop]);
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::ProbeTailRemote { pane, machine, start: false, probe_gen: 1 })
            if *pane == desktop && machine == &build
    )));
    assert!(matches!(
        w.browsers.panes[&desktop].mode,
        BrowserMode::RemoteDesktop { ref machine, status: RemoteDesktopStatus::Checking, .. } if machine == &build
    ));

    // Opening a standalone Remote Desktop tab does NOT reuse the split pane.
    let tab_pane = w.open_remote_desktop_tab(build.clone());
    assert_ne!(tab_pane, desktop);

    // Both panes sharing the same TailRemote host keep the allowlist active until the last closes.
    let viewer = "https://dev.tail9a2f.ts.net:7443".to_string();
    w.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready));
    w.on_browser_notice(BrowserNotice::RemoteDesktop {
        pane: desktop,
        probe_gen: 1,
        status: RemoteDesktopStatus::Ready { url: viewer.clone() },
    });
    w.on_browser_notice(BrowserNotice::RemoteDesktop {
        pane: tab_pane,
        probe_gen: 1,
        status: RemoteDesktopStatus::Ready { url: viewer },
    });
    let _ = w.take_effects();

    assert!(w.close_browser(desktop));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Browser(BrowserEffect::ClearAllowedHost { .. }))));

    assert!(w.close_browser(tab_pane));
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::ClearAllowedHost { host, port: 7443 }) if host == "dev.tail9a2f.ts.net"
    )));
}

#[test]
fn helper_exit_marks_affected_browsers_and_clears_created_state() {
    let (mut w, _) = connected_one();
    let pane = w.open_browser_tab(Some("https://example.com".into()));
    w.on_browser_notice(BrowserNotice::Runtime(RuntimeStatus::Ready));
    let id = w.browsers.panes[&pane].id;
    assert!(w.browsers.created.contains(&id));

    w.on_browser_notice(BrowserNotice::HelperExited { is_agent: false });
    assert!(!w.browsers.created.contains(&id));
    assert!(matches!(w.browsers.panes[&pane].status, RuntimeStatus::Failed(_)));
}

#[test]
fn remote_desktop_is_a_customisable_quick_action_on_machine_and_pane_bar() {
    use crate::model::quick_actions::{Panel, Placed, Surface};
    use crate::model::workspace::quick_actions::{ActionRow, PressedAt};

    let (mut w, build, term_pane) = far_shell(3);
    let local = w.machines.local_id().clone();
    let rd = Placed::Panel(Panel::RemoteDesktop);

    // Appears by default on owned remote machines & pane bars, never on this machine.
    let remote_row = PressedAt::Row(ActionRow::Machine { machine: build.clone() });
    let local_row = PressedAt::Row(ActionRow::Machine { machine: local });
    assert!(w.quick_buttons(Surface::Machine, &remote_row).iter().any(|b| b.placed == rd));
    assert!(!w.quick_buttons(Surface::Machine, &local_row).iter().any(|b| b.placed == rd));
    assert!(w.quick_buttons(Surface::PaneBar, &PressedAt::PaneBar(term_pane)).iter().any(|b| b.placed == rd));

    // Pressing from pane bar splits Remote Desktop beside the terminal; pressing from machine row opens a tab.
    let _ = w.take_effects();
    w.run_quick_action(&rd, &PressedAt::PaneBar(term_pane)).unwrap();
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::Browser(BrowserEffect::ProbeTailRemote { machine, start: false, .. }) if machine == &build
    )));

    // Users can remove it via Settings -> Quick actions (QuickOp::Show { on: false }).
    w.quick_action_op(crate::model::workspace::quick_actions::QuickOp::Show {
        placed: rd.clone(),
        surface: Surface::Machine,
        on: false,
    });
    let Some(crate::model::quick_actions::Change::Edit(edited)) = w.quick_actions.take_change() else {
        panic!("expected quick actions edit")
    };
    assert!(!edited.to.surfaces.list(Surface::Machine).contains(&rd));
}
