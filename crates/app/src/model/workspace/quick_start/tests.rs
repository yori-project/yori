//! Model tests for the first-launch quick start guide and first-click
//! preferred agent picker.

use super::super::Effect;
use super::super::Workspace;
use super::super::tests::{connected, dialed, geometry};
use crate::model::catalog::Installed;
use crate::model::commands::Command;
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::MachineId;
use crate::model::quick_start::Step;
use crate::model::state::{UiFacts, state};
use std::path::PathBuf;
use yori_client::{Gives, Group, GroupId, Pin, PinId, Pinned, Pins};

fn install_agents(w: &mut Workspace, machine: &MachineId, names: &[&str]) {
    let mut installed = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
    for name in names {
        installed.paths.insert((*name).into(), format!("/usr/bin/{name}"));
    }
    w.on_looked(machine, Ok(installed));
}

fn pin(folder: &str) -> Pin {
    Pin { id: PinId::fresh(), folder: PathBuf::from(folder) }
}

fn pins_of(pinned: Vec<Pinned>) -> Pins {
    Pins { pinned, read_only: None, kept_unseen: 0 }
}

#[test]
fn fresh_launch_opens_quick_start_and_existing_layout_does_not() {
    let mut fresh = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    assert!(fresh.quick_start_pending);
    assert_eq!(fresh.win().quick_start.as_ref().map(|q| q.step), Some(Step::Connect));
    assert!(fresh.saved().window.quick_start_pending);

    fresh.close_quick_start();
    assert!(!fresh.quick_start_pending);
    assert!(fresh.win().quick_start.is_none());
    let saved = fresh.saved();
    assert!(!saved.window.quick_start_pending);

    let reopened = Workspace::new(Keymap::defaults(Platform::Mac), Some(saved), "box".into(), Some("/home/me".into()));
    assert!(!reopened.quick_start_pending);
    assert!(reopened.win().quick_start.is_none());
}

#[test]
fn jump_command_reopens_quick_start_without_rearming_first_launch() {
    let mut w = connected(None, vec![]);
    w.close_quick_start();
    let local = w.machines.local_id().clone();
    w.win_mut().sidebar_visible = false;
    w.machines.collapsed.insert(local.clone());

    assert!(w.jump_items().iter().any(|i| i.title.in_english() == "Quick start"));
    w.run(Command::QuickStart, &[]).unwrap();
    assert!(w.win().sidebar_visible);
    assert!(!w.machines.collapsed.contains(&local));
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::Connect));
    assert!(!w.quick_start_pending, "reopening via Jump does not re-arm auto-open");
}

#[test]
fn stepping_and_live_completion_track_each_feature() {
    let mut w = connected(None, vec![]);
    let local = w.machines.local_id().clone();
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::Connect));
    assert!(!w.quick_start_step_done(Step::Connect));
    w.on_machines(vec![dialed("build", 3, Gives::Owner)]);
    assert!(w.quick_start_step_done(Step::Connect));

    w.quick_start_next();
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::Folders));
    assert!(!w.quick_start_step_done(Step::Folders));
    w.quick_start_show_folders();
    assert!(w.quick_start_step_done(Step::Folders));

    w.quick_start_next();
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::Pins));
    assert!(!w.quick_start_step_done(Step::Pins));
    w.on_machine_pins(&local, Some(pins_of(vec![Pinned::Pin(pin("/home/me/api"))])));
    assert!(w.quick_start_step_done(Step::Pins));

    w.quick_start_next();
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::Groups));
    assert!(!w.quick_start_step_done(Step::Groups));
    w.on_machine_pins(
        &local,
        Some(pins_of(vec![Pinned::Group(Group {
            id: GroupId::fresh(),
            name: "product".into(),
            pins: vec![pin("/home/me/api"), pin("/home/me/web")],
        })])),
    );
    assert!(w.quick_start_step_done(Step::Groups));

    w.quick_start_next();
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::QuickActions));
    assert!(!w.quick_start_step_done(Step::QuickActions));
    w.open_quick_actions_settings(crate::model::quick_actions::Surface::Machine);
    assert!(w.quick_start_step_done(Step::QuickActions));

    w.quick_start_next();
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::QuickAgent));
    w.quick_start_prev();
    assert_eq!(w.win().quick_start.as_ref().map(|q| q.step), Some(Step::QuickActions));
}

#[test]
fn quick_start_picks_preferred_agent_and_starts_it() {
    let mut w = connected(None, vec![]);
    let local = w.machines.local_id().clone();
    install_agents(&mut w, &local, &["claude", "codex"]);
    w.on_machine_pins(&local, Some(pins_of(vec![Pinned::Pin(pin("/home/me/api"))])));
    w.take_effects();

    // Advance to the final QuickAgent step and choose Codex.
    for _ in 0..Step::ALL.len() - 1 {
        w.quick_start_next();
    }
    w.quick_start_select_agent("codex".into());
    let s = state(&w, &UiFacts::default());
    assert_eq!(s["quick_start"]["step"], "quick-agent");
    assert_eq!(s["quick_start"]["selected_agent"], "codex");

    let id = w.finish_quick_start_agent().unwrap();
    assert_eq!(id, "codex");
    assert_eq!(w.agent.as_deref(), Some("codex"));
    assert!(w.preferred_agent_asked);
    assert!(!w.quick_start_pending);
    assert!(w.win().quick_start.is_none());
    let effects = w.take_effects();
    let started = effects.iter().find_map(|e| match e {
        Effect::Start { what, .. } => Some(what),
        _ => None,
    });
    let started = started.expect("starting preferred agent emits Effect::Start");
    assert_eq!(started.folder.as_deref(), Some(std::path::Path::new("/home/me/api")));
}

#[test]
fn pin_quick_agent_asks_when_multiple_agents_installed_and_remembers_choice() {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.set_geometry(geometry());
    w.on_connected();
    w.on_sessions(vec![]);
    let local = w.machines.local_id().clone();
    let api = pin("/home/me/api");
    w.on_machine_pins(&local, Some(pins_of(vec![Pinned::Pin(api)])));

    // Single installed agent: no prompt needed.
    install_agents(&mut w, &local, &["claude"]);
    assert!(!w.needs_preferred_agent(&local));

    // Multiple installed agents, no preferred agent yet: asks first.
    install_agents(&mut w, &local, &["claude", "codex"]);
    assert!(w.needs_preferred_agent(&local));
    let entry = w.pin_agent(&local).unwrap().clone();
    assert_eq!(
        w.pin_agent_button_tip(&local, &entry, "api", "box").in_english(),
        "Choose preferred agent for api on box"
    );

    w.open_agent_picker(&local, std::path::PathBuf::from("/home/me/api")).unwrap();
    let s = state(&w, &UiFacts::default());
    assert_eq!(s["agent_picker"]["pin_name"], "api");
    assert_eq!(s["agent_picker"]["agents"], serde_json::json!(["claude-code", "codex"]));

    w.step_agent_picker(1);
    assert_eq!(w.win().agent_picker.as_ref().map(|p| p.selected), Some(1));
    w.take_effects();
    let id = w.pick_preferred_agent(None).unwrap();
    assert_eq!(id, "codex");
    assert_eq!(w.agent.as_deref(), Some("codex"));
    assert!(w.preferred_agent_asked);
    assert!(w.win().agent_picker.is_none());
    assert!(!w.needs_preferred_agent(&local));
    assert!(w.saved().window.preferred_agent_asked);
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
}

#[test]
fn agent_picker_most_used_stops_asking_and_starts_agent() {
    let mut w = connected(None, vec![]);
    let local = w.machines.local_id().clone();
    let api = pin("/home/me/api");
    w.on_machine_pins(&local, Some(pins_of(vec![Pinned::Pin(api)])));
    install_agents(&mut w, &local, &["claude", "codex"]);

    w.open_agent_picker(&local, std::path::PathBuf::from("/home/me/api")).unwrap();
    w.close_agent_picker();
    assert!(!w.preferred_agent_asked, "cancelling does not mark asked");

    w.open_agent_picker(&local, std::path::PathBuf::from("/home/me/api")).unwrap();
    w.take_effects();
    w.pick_most_used_agent().unwrap();
    assert_eq!(w.agent, None);
    assert!(w.preferred_agent_asked);
    assert!(!w.needs_preferred_agent(&local));
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
}
