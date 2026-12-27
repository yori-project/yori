//! Event-loop side of the microphone capture worker (mirrors `ui/voice.rs`):
//! executes [`MicCommand`]s emitted by the pure model, dispatches clicks on
//! [`MicHit`], receives generation-stamped RMS levels and OS power/device
//! events via [`UserEvent::Mic`], and closes OS capture cleanly on quit/sleep.

use super::mic::{self, CaptureEvent, CaptureMode, CaptureSession, MicUiEvent};
use super::{App, UserEvent, event_loop};
use crate::model::mic::{MicCommand, MicHit};

impl App {
    /// Human-only `mic.toggle` command handler (refuses programmatic activation
    /// over `app.sock` in non-harness builds and redraws all windows).
    pub(super) fn run_mic_toggle(&mut self) -> Result<(), crate::language::Said> {
        if self.automation_request && !self.workspace.mic.toggled_on {
            return Err(crate::language::Said::AsSent("microphone can only be toggled directly by the user".into()));
        }
        let res = self.workspace.mic_toggle();
        self.redraw_all();
        res
    }

    /// Handle a click on a microphone UI control.
    pub(super) fn press_mic(&mut self, hit: MicHit) {
        if self.automation_request && !self.workspace.mic.toggled_on && !self.workspace.mic.testing_meter {
            return;
        }
        match hit {
            MicHit::TopPill => {
                let _ = self.workspace.mic_toggle();
            }
            MicHit::Pane(pane) => {
                let _ = self.workspace.mic_toggle_pane(pane);
            }
            MicHit::SettingsTest => self.workspace.mic_toggle_test_meter(),
        }
        self.redraw_all();
    }

    /// Hard auto-off on system sleep, suspend, or screen lock (M10i Q5).
    pub(super) fn on_system_sleep_or_lock(&mut self) {
        if self.workspace.mic.toggled_on || self.workspace.mic.testing_meter || self.mic_capture.is_some() {
            self.workspace.mic_turn_off(None);
            self.sync_mic();
            self.redraw_all();
        }
    }

    /// Apply any pending OS capture open/close commands decided by the model.
    pub(super) fn sync_mic(&mut self) {
        for cmd in self.workspace.mic.take_capture_commands() {
            match cmd {
                MicCommand::OpenStream { device } => self.start_mic_capture(device, CaptureMode::Stream),
                MicCommand::OpenTestMeter { device } => self.start_mic_capture(device, CaptureMode::TestMeter),
                MicCommand::CloseCapture => {
                    self.mic_capture_gen = self.mic_capture_gen.wrapping_add(1);
                    if let Some(mut session) = self.mic_capture.take() {
                        session.stop();
                    }
                }
            }
        }
    }

    fn start_mic_capture(&mut self, device: Option<String>, mode: CaptureMode) {
        self.mic_capture_gen = self.mic_capture_gen.wrapping_add(1);
        let generation = self.mic_capture_gen;
        if let Some(mut old) = self.mic_capture.take() {
            old.stop();
        }
        let audio_tx = (mode == CaptureMode::Stream).then(|| self.bridge.mic_audio_tx());
        let proxy = self.proxy.clone();
        self.mic_capture = Some(CaptureSession::start(device, mode, audio_tx, move |ev| {
            event_loop::send(&proxy, UserEvent::Mic(MicUiEvent::Capture(generation, ev)));
        }));
    }

    /// Take an event from microphone background threads into the model.
    pub(super) fn heard_mic_ui(&mut self, event: MicUiEvent) {
        match event {
            MicUiEvent::Capture(generation, ev) => {
                if generation != self.mic_capture_gen {
                    return;
                }
                let redraw = !matches!(ev, CaptureEvent::Level(_)) || self.workspace.mic.needs_level();
                self.workspace.on_mic_capture_event(ev);
                self.sync_mic();
                if redraw {
                    self.redraw_all();
                }
            }
            MicUiEvent::Devices(devices) => {
                self.workspace.mic.set_devices(devices);
                self.redraw_all();
            }
            MicUiEvent::SystemSleepOrLock => self.on_system_sleep_or_lock(),
        }
    }

    /// Populate available input devices off the UI thread at startup.
    pub(super) fn discover_mic_devices(&self) {
        let proxy = self.proxy.clone();
        let _ = std::thread::Builder::new().name("yori-mic-devices".into()).spawn(move || {
            let devices: Vec<(String, String)> =
                mic::list_input_devices().into_iter().map(|d| (d.id, d.name)).collect();
            event_loop::send(&proxy, UserEvent::Mic(MicUiEvent::Devices(devices)));
        });
    }
}
