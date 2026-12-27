//! Cross-platform microphone capture thread (M10i T10i.4).
//!
//! - `harness` builds: synthetic 440 Hz sine wave (no audio hardware needed in CI)
//! - Linux: pure-Rust `pulseaudio` native client
//! - macOS / Windows: `cpal` (CoreAudio / WASAPI)

pub mod codec;
#[cfg(all(any(target_os = "macos", target_os = "windows"), not(feature = "harness")))]
mod cpal_backend;
#[cfg(feature = "harness")]
mod harness_backend;
pub mod power;
#[cfg(all(target_os = "linux", not(feature = "harness")))]
mod pulse_backend;

use bytes::Bytes;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};

/// One available audio input device on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDevice {
    /// Stable identifier persisted in `settings.toml` (`mic_device`).
    pub id: String,
    /// Human-readable device label.
    pub name: String,
    /// Whether this is the OS's current default input device.
    pub is_default: bool,
}

/// Encoded 20 ms microphone frame sent from the capture thread to the bridge.
#[derive(Debug, Clone)]
pub struct CapturedFrame {
    /// Monotonic frame sequence number.
    pub seq: u32,
    /// Opus-encoded 20 ms mono packet bytes.
    pub payload: Bytes,
    /// Local capture timestamp used for stale-frame dropping (> 100 ms).
    pub captured_at: Instant,
}

/// Notifications sent from the capture thread back to the UI event loop.
#[derive(Debug, Clone)]
pub enum CaptureEvent {
    /// Throttled RMS level update (`0.0..=1.0`, at most 15 Hz while active).
    Level(f32),
    /// Pinned device was unplugged or vanished while capturing.
    DeviceLost(String),
    /// OS microphone permission was denied or revoked.
    PermissionDenied,
    /// Non-permission capture failure.
    Failed(String),
}

/// Messages delivered from microphone worker threads to the UI event loop.
#[derive(Debug, Clone)]
pub enum MicUiEvent {
    /// Capture worker level or error event, tagged with capture generation id.
    Capture(u64, CaptureEvent),
    /// Available input devices as `(id, name)`.
    Devices(Vec<(String, String)>),
    /// System is preparing to sleep, suspend, or lock its screen (auto-off).
    SystemSleepOrLock,
}

/// Purpose of an active capture session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    /// Streaming encoded Opus frames to the bridge AND metering RMS.
    Stream,
    /// Local-only Settings → Microphone level meter test (no frames sent).
    TestMeter,
}

/// Minimum interval between RMS UI level updates (≤ 15 Hz, M10i T10i.4).
pub(super) const LEVEL_INTERVAL: Duration = Duration::from_millis(67);

/// Arguments passed into the platform microphone capture worker thread.
pub(super) struct CaptureArgs {
    pub device_id: Option<String>,
    pub mode: CaptureMode,
    pub audio_tx: Option<mpsc::Sender<CapturedFrame>>,
    pub stop: Arc<AtomicBool>,
    #[cfg_attr(not(all(target_os = "linux", not(feature = "harness"))), allow(dead_code))]
    pub stop_rx: watch::Receiver<bool>,
    pub on_event: Box<dyn Fn(CaptureEvent) + Send>,
}

/// Handle to a running capture worker thread; stopping or dropping signals
/// shutdown without blocking the UI thread.
pub struct CaptureSession {
    stop: Arc<AtomicBool>,
    stop_tx: watch::Sender<bool>,
}

impl CaptureSession {
    /// Start capturing from `device_id` (`None` = system default) in `mode`.
    /// Encoded Opus packets are pushed into `audio_tx` (only in `Stream` mode);
    /// throttled RMS levels and errors are sent via `on_event`.
    pub fn start(
        device_id: Option<String>,
        mode: CaptureMode,
        audio_tx: Option<mpsc::Sender<CapturedFrame>>,
        on_event: impl Fn(CaptureEvent) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (stop_tx, stop_rx) = watch::channel(false);
        let args = CaptureArgs { device_id, mode, audio_tx, stop: stop.clone(), stop_rx, on_event: Box::new(on_event) };
        let _ = std::thread::Builder::new().name("yori-mic-capture".into()).spawn(move || run_capture(args));
        Self { stop, stop_tx }
    }

    /// Signal capture to stop immediately without blocking the UI thread.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.stop_tx.send(true);
    }
}

impl Drop for CaptureSession {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Enumerate available input devices on this machine (off the render path).
pub fn list_input_devices() -> Vec<InputDevice> {
    #[cfg(feature = "harness")]
    {
        harness_backend::list_devices()
    }
    #[cfg(all(target_os = "linux", not(feature = "harness")))]
    {
        pulse_backend::list_devices()
    }
    #[cfg(all(any(target_os = "macos", target_os = "windows"), not(feature = "harness")))]
    {
        cpal_backend::list_devices()
    }
    #[cfg(not(any(feature = "harness", target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        Vec::new()
    }
}

fn run_capture(args: CaptureArgs) {
    #[cfg(feature = "harness")]
    {
        harness_backend::run(args);
    }
    #[cfg(all(target_os = "linux", not(feature = "harness")))]
    {
        pulse_backend::run(args);
    }
    #[cfg(all(any(target_os = "macos", target_os = "windows"), not(feature = "harness")))]
    {
        cpal_backend::run(args);
    }
    #[cfg(not(any(feature = "harness", target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        (args.on_event)(CaptureEvent::Failed("microphone capture is not supported on this platform".into()));
    }
}
