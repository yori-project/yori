//! Workspace integration tests for embedded Browser panes (Gate M8g).

use crate::model::browser::protocol::{HelperMsg, HostMsg};
use crate::model::browser::state::{AddressEdit, BrowserEffect, BrowserNotice};
use crate::model::browser::{BrowserMode, BrowserPlace, Hit, RuntimeStatus};
use crate::model::forwards::tests::forward;
use crate::model::forwards::{Asker, ForwardsEffect, ForwardsNotice};
use crate::model::layout::Axis;
use crate::model::workspace::Effect;
use crate::model::workspace::tests::{connected_one, far_shell};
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
    assert!(w.browsers.panes[&pane].address_selected);
    w.browser_address_edit(pane, AddressEdit::Insert("https://new.test".into()));
    assert_eq!(w.browsers.panes[&pane].address, "https://new.test");
    assert!(!w.browsers.panes[&pane].address_selected);

    w.browser_address_edit(pane, AddressEdit::SelectAll);
    assert!(w.browsers.panes[&pane].address_selected);
    w.browser_address_edit(pane, AddressEdit::Backspace);
    assert_eq!(w.browsers.panes[&pane].address, "");
    assert!(!w.browsers.panes[&pane].address_selected);
}
