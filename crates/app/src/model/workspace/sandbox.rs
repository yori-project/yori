//! Workspace state transitions for the local sandbox machine (M10j).

use super::super::machines::MachineId;
use super::super::sandbox::{SandboxEffect, SandboxFeedback, SandboxHit, SandboxNotice};
use super::{Effect, Workspace};
use std::path::PathBuf;
use yori_sandbox::{HostVisibility, SandboxPhase};

impl Workspace {
    /// True when `machine` is the active local hardware-isolated sandbox VM.
    pub fn is_sandbox_machine(&self, machine: &MachineId) -> bool {
        self.machines.sandbox_id.as_ref().is_some_and(|id| id == machine)
            || self.machines.get(machine).is_some_and(|m| m.is_sandbox)
    }

    /// Handle a click on a control in the Settings → Machines sandbox card.
    pub fn press_sandbox(&mut self, hit: SandboxHit) {
        if !self.sandbox.supported {
            return;
        }
        if hit == SandboxHit::CancelReset {
            self.sandbox.confirm_reset = false;
            return;
        }
        if self.sandbox.busy {
            return;
        }
        self.sandbox.feedback = None;
        match hit {
            SandboxHit::StartOrStop => self.toggle_sandbox_running(),
            SandboxHit::Restart => self.restart_sandbox(),
            SandboxHit::AskReset => self.sandbox.confirm_reset = true,
            SandboxHit::ConfirmReset => self.confirm_sandbox_reset(),
            SandboxHit::RepairImage => self.repair_sandbox_image(),
            SandboxHit::SubmitMount | SandboxHit::SubmitClone => {
                let _ = self.apply_card_field();
            }
            other => self.apply_sandbox_option(other),
        }
    }

    fn apply_sandbox_option(&mut self, hit: SandboxHit) {
        self.sandbox.confirm_reset = false;
        match hit {
            SandboxHit::Visibility(vis) => self.set_sandbox_visibility(vis),
            SandboxHit::Network(net) if self.sandbox.config.network != net => {
                self.sandbox.config.network = net;
                self.save_sandbox_config();
            }
            SandboxHit::ToggleRosetta => {
                self.sandbox.config.rosetta = !self.sandbox.config.rosetta;
                self.save_sandbox_config();
            }
            SandboxHit::RemoveMount(guest_name) if self.sandbox.config.remove_mount(&guest_name) => {
                self.save_sandbox_config();
            }
            _ => {}
        }
    }

    /// Submit a host project folder path to mount RW into `/workspace/<name>`.
    pub(super) fn submit_sandbox_mount(&mut self, raw_path: String) {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() || self.sandbox.busy {
            return;
        }
        let path = expand_tilde(trimmed, self.home.as_deref());
        self.sandbox.busy = true;
        self.sandbox.confirm_reset = false;
        self.sandbox.feedback = None;
        self.effects
            .push(Effect::Sandbox(SandboxEffect::AddMount { config: self.sandbox.config.clone(), host_path: path }));
    }

    /// Submit a host project folder path to clone into `/home/yori/projects/`.
    pub(super) fn submit_sandbox_clone(&mut self, raw_path: String) {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() || self.sandbox.busy {
            return;
        }
        let path = expand_tilde(trimmed, self.home.as_deref());
        self.sandbox.busy = true;
        self.sandbox.confirm_reset = false;
        self.sandbox.feedback = None;
        self.effects.push(Effect::Sandbox(SandboxEffect::CloneProject { host_path: path }));
    }

    /// Apply a notice from the bridge's serialized sandbox worker.
    pub fn on_sandbox(&mut self, notice: SandboxNotice) {
        match notice {
            SandboxNotice::Loaded { config, status, verified_id, problems } => {
                self.sandbox.config = config;
                self.sandbox.initial_loaded = true;
                let feedback = problems.into_iter().next().map(SandboxFeedback::Error);
                self.apply_sandbox_status(status, verified_id, feedback);
                self.sandbox.busy = false;
                self.restore_if_ready();
            }
            SandboxNotice::Status { config, status, verified_id, feedback } => {
                if let Some(cfg) = config {
                    self.sandbox.config = cfg;
                }
                self.apply_sandbox_status(status, verified_id, feedback);
            }
            SandboxNotice::ConfigUpdated { config, status, feedback } => {
                self.sandbox.config = config;
                self.sandbox.status = status;
                self.sandbox.busy = false;
                if let Some(fb) = feedback {
                    self.sandbox.feedback = Some(fb);
                }
                self.sync_sandbox_machine_state();
            }
            SandboxNotice::Cloned(result) => {
                self.sandbox.busy = false;
                self.sandbox.feedback = Some(match result {
                    Ok(out) => SandboxFeedback::Cloned { guest_path: out.guest_path },
                    Err(err) => SandboxFeedback::Error(err),
                });
            }
        }
    }

    fn apply_sandbox_status(
        &mut self,
        status: yori_sandbox::SandboxStatus,
        verified_id: Option<MachineId>,
        feedback: Option<SandboxFeedback>,
    ) {
        self.sandbox.status = status;
        if verified_id.is_some() || self.sandbox.status.phase == SandboxPhase::Off {
            self.sandbox.verified_id = verified_id;
        }
        self.sandbox.busy = false;
        if let Some(fb) = feedback {
            self.sandbox.feedback = Some(fb);
        }
        self.sync_sandbox_machine_state();
    }

    fn toggle_sandbox_running(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.busy = true;
        if self.sandbox.is_stoppable() {
            let mut cfg = self.sandbox.config.clone();
            cfg.enabled = false;
            self.sandbox.config.enabled = false;
            self.sync_sandbox_machine_state();
            self.effects.push(Effect::Sandbox(SandboxEffect::Stop(cfg)));
        } else {
            let mut cfg = self.sandbox.config.clone();
            cfg.enabled = true;
            self.effects.push(Effect::Sandbox(SandboxEffect::Start(cfg)));
        }
    }

    fn restart_sandbox(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.busy = true;
        self.effects.push(Effect::Sandbox(SandboxEffect::Restart(self.sandbox.config.clone())));
    }

    fn confirm_sandbox_reset(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.busy = true;
        self.sandbox.config.enabled = false;
        self.sync_sandbox_machine_state();
        self.effects.push(Effect::Sandbox(SandboxEffect::ResetDisk));
    }

    fn repair_sandbox_image(&mut self) {
        self.sandbox.confirm_reset = false;
        self.sandbox.busy = true;
        self.effects.push(Effect::Sandbox(SandboxEffect::RepairImage));
    }

    fn set_sandbox_visibility(&mut self, vis: HostVisibility) {
        if self.sandbox.config.visibility == vis {
            return;
        }
        self.sandbox.config.visibility = vis;
        self.sync_sandbox_machine_state();
        self.save_sandbox_config();
    }

    fn save_sandbox_config(&mut self) {
        self.effects.push(Effect::Sandbox(SandboxEffect::SaveConfig(self.sandbox.config.clone())));
    }

    pub(super) fn sync_sandbox_machine_state(&mut self) {
        let hide = self.sandbox.hides_local();
        let id = self.sandbox.machine_id();
        let changed = self.machines.sandbox_hides_local != hide || self.machines.sandbox_id != id;
        self.machines.sandbox_hides_local = hide;
        self.machines.set_sandbox_id(id);
        if changed {
            self.keep_machines();
        }
        self.enforce_sandbox_clipboard_guard();
    }

    fn enforce_sandbox_clipboard_guard(&mut self) {
        let Some(sid) = self.machines.sandbox_id.clone() else { return };
        let setup = self.screen_setup_for(&sid);
        for pane in self.panes.values_mut() {
            if pane.machine == sid {
                pane.set_setup(&setup);
            }
        }
    }
}

fn expand_tilde(raw: &str, home: Option<&std::path::Path>) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/")
        && let Some(h) = home
    {
        return h.join(rest);
    }
    PathBuf::from(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::keymap::Keymap;
    use yori_sandbox::{NetworkMode, SandboxConfig, SandboxEndpoint, SandboxStatus};

    fn test_workspace() -> Workspace {
        let mut w = Workspace::new(
            Keymap::defaults(crate::model::keymap::Platform::Mac),
            None,
            "my-mac".into(),
            Some(PathBuf::from("/Users/alice")),
        );
        w.sandbox.supported = true;
        w
    }

    #[test]
    fn start_stop_follows_live_phase_and_requires_reset_confirmation() {
        let mut w = test_workspace();
        w.effects.clear();
        // Start when stopped (even if enabled was previously true after a crash/reboot)
        w.sandbox.config.enabled = true;
        w.press_sandbox(SandboxHit::StartOrStop);
        assert!(matches!(w.effects.last(), Some(Effect::Sandbox(SandboxEffect::Start(_)))));

        // Busy ignores overlapping clicks
        let count = w.effects.len();
        w.press_sandbox(SandboxHit::StartOrStop);
        assert_eq!(w.effects.len(), count);

        // Reset disk requires confirmation first
        w.sandbox.busy = false;
        w.press_sandbox(SandboxHit::AskReset);
        assert!(w.sandbox.confirm_reset);
        assert_eq!(w.effects.len(), count);

        w.press_sandbox(SandboxHit::ConfirmReset);
        assert!(!w.sandbox.confirm_reset);
        assert!(matches!(w.effects.last(), Some(Effect::Sandbox(SandboxEffect::ResetDisk))));
    }

    #[test]
    fn sandbox_only_mode_never_falls_back_to_unrelated_server_and_blocks_osc52() {
        let mut w = test_workspace();
        w.setup.clipboard_writes = true;
        let ep = SandboxEndpoint {
            public_key: "yori-key-test".into(),
            fingerprint: "0123456789abcdef".into(),
            udp_addr: "127.0.0.1:41234".into(),
            network: NetworkMode::Internet,
            pid: 42,
        };
        let sb_id = MachineId::new("0123456789abcdef");
        w.on_sandbox(SandboxNotice::Loaded {
            config: SandboxConfig {
                enabled: true,
                visibility: HostVisibility::SandboxOnly,
                ..SandboxConfig::default()
            },
            status: SandboxStatus::running(ep, false),
            verified_id: Some(sb_id.clone()),
            problems: Vec::new(),
        });
        assert!(w.machines.local_hidden());
        assert!(w.machines.starred_now().is_err());
        assert!(!w.screen_setup_for(&sb_id).clipboard_writes);
        assert!(w.screen_setup_for(&w.machines.local_id().clone()).clipboard_writes);
    }

    #[test]
    fn failed_start_does_not_hide_local_and_visibility_toggle_preserves_star() {
        let mut w = test_workspace();
        let remote = MachineId::new("1111111111111111");
        let sb_id = MachineId::new("2222222222222222");
        w.on_machines(vec![
            yori_client::Machine {
                name: "build".into(),
                fingerprint: yori_client::Fingerprint::parse("1111111111111111").unwrap(),
                addresses: vec!["10.0.0.2:4710".into()],
                gives: yori_client::Gives::Owner,
                ssh: None,
                last_seen: None,
                let_in: Vec::new(),
                relay: None,
            },
            yori_client::Machine {
                name: "Mac Sandbox".into(),
                fingerprint: yori_client::Fingerprint::parse("2222222222222222").unwrap(),
                addresses: vec!["127.0.0.1:41234".into()],
                gives: yori_client::Gives::Owner,
                ssh: None,
                last_seen: None,
                let_in: Vec::new(),
                relay: None,
            },
        ]);
        w.machines.set_star(&remote);
        w.sandbox.config.visibility = HostVisibility::SandboxOnly;
        w.sandbox.config.enabled = false;
        w.press_sandbox(SandboxHit::StartOrStop);
        // Pressing Start must NOT hide This Mac before the VM actually starts.
        assert!(!w.machines.local_hidden());
        assert!(!w.sandbox.config.enabled);

        // Once running, SandboxOnly targets sandbox without overwriting user's saved star.
        let ep = SandboxEndpoint {
            public_key: "a".repeat(52),
            fingerprint: "2222222222222222".into(),
            udp_addr: "127.0.0.1:41234".into(),
            network: NetworkMode::Internet,
            pid: 42,
        };
        w.on_sandbox(SandboxNotice::Status {
            config: Some(SandboxConfig {
                enabled: true,
                visibility: HostVisibility::SandboxOnly,
                ..SandboxConfig::default()
            }),
            status: SandboxStatus::running(ep, false),
            verified_id: Some(sb_id.clone()),
            feedback: Some(SandboxFeedback::Running),
        });
        assert!(w.machines.local_hidden());
        assert_eq!(w.machines.starred().id, sb_id);
        assert_eq!(w.machines.star.as_ref(), Some(&remote));

        // Switching back to Show both restores the user's saved star.
        w.press_sandbox(SandboxHit::Visibility(HostVisibility::Both));
        assert!(!w.machines.local_hidden());
        assert_eq!(w.machines.starred().id, remote);
    }

    #[test]
    fn sandbox_only_routes_new_tab_and_agent_menu_away_from_hidden_host_tab() {
        let mut w = super::super::tests::connected(None, vec![]);
        w.sandbox.supported = true;
        let sb_id = MachineId::new("2222222222222222");
        w.on_machines(vec![yori_client::Machine {
            name: "Mac Sandbox".into(),
            fingerprint: yori_client::Fingerprint::parse("2222222222222222").unwrap(),
            addresses: vec!["127.0.0.1:41234".into()],
            gives: yori_client::Gives::Owner,
            ssh: None,
            last_seen: None,
            let_in: Vec::new(),
            relay: None,
        }]);
        let sb = w.machines.get_mut(&sb_id).unwrap();
        sb.reach = crate::model::machines::Reach::Local;
        sb.listed = true;
        // Open a host tab while Both is active.
        w.new_session(crate::model::run::Run::Shell).unwrap();
        let ep = SandboxEndpoint {
            public_key: "a".repeat(52),
            fingerprint: "2222222222222222".into(),
            udp_addr: "127.0.0.1:41234".into(),
            network: NetworkMode::Internet,
            pid: 42,
        };
        w.on_sandbox(SandboxNotice::Loaded {
            config: SandboxConfig {
                enabled: true,
                visibility: HostVisibility::SandboxOnly,
                ..SandboxConfig::default()
            },
            status: SandboxStatus::running(ep, false),
            verified_id: Some(sb_id.clone()),
            problems: Vec::new(),
        });
        assert_eq!(w.new_tab_machine(), Some(sb_id.clone()));
        w.effects.clear();
        w.new_tab_in_session(crate::model::run::Run::Shell).unwrap();
        assert!(matches!(w.effects.last(), Some(Effect::Start { machine, .. }) if machine == &sb_id));
    }
}
